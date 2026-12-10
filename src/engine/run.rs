//! The engine's task and its handle.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use tokio::sync::{mpsc, oneshot, watch};

use super::doc::{self, Kind, ScreenView, View};
use crate::ddc::worker::{Worker, WorkerEvent};
use crate::ddc::{DdcBackend, DdcDisplay, DdcError, DdcHandle};
use crate::levels::{self, Range};
use crate::pairing::{self, DisplayId, Pairing, ScreenId};
use crate::plasma::{self, OutputChange, PEAK_NITS, Plasma, PlasmaError, PlasmaScreen};
use crate::settings::{self, PairingMemory, Settings};

/// What the document says of a screen whose display failed twice
/// (AC-MON-006.4).
const NOT_RESPONDING: &str = "Not responding over DDC/CI";

/// Why the engine refused a request (AC-MON-008.5). `Display` gives the
/// readable message the D-Bus error carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    /// No screen has this output name.
    NoScreen(String),
    /// A level outside 0–100.
    BadLevel,
    /// The screen's main slider has nothing to drive (AC-MON-007.3).
    NoBrightness(String),
    /// Detection hasn't decided the screen's kind yet (AC-MON-002.4).
    Detecting(String),
    /// An HDR request for a screen without HDR (AC-MON-007.3).
    NoHdr(String),
    /// HDR peak or normal brightness while HDR is off.
    HdrOff(String),
    /// A percent or nits value outside its range (AC-MON-007.2).
    OutOfRange,
    /// Plasma refused the change, with its reason.
    Plasma(String),
    /// The engine has stopped: the service is shutting down.
    Stopped,
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::NoScreen(output) => write!(f, "No screen {output}"),
            EngineError::BadLevel => f.write_str("Level must be 0 to 100"),
            EngineError::NoBrightness(output) => write!(f, "No brightness control on {output}"),
            EngineError::Detecting(output) => write!(f, "Still looking for DDC/CI on {output}"),
            EngineError::NoHdr(output) => write!(f, "{output} doesn't support HDR"),
            EngineError::HdrOff(output) => write!(f, "HDR is off on {output}"),
            EngineError::OutOfRange => f.write_str("Out of range"),
            EngineError::Plasma(reason) => f.write_str(reason),
            EngineError::Stopped => f.write_str("Kuantum is stopping"),
        }
    }
}

impl std::error::Error for EngineError {}

type Reply<T> = oneshot::Sender<T>;

/// A request to the engine, with where its answer goes.
enum Command {
    SetLevel { output: String, level: i32, reply: Reply<Result<(), EngineError>> },
    BeginAllDrag { reply: Reply<()> },
    SetAllLevel { level: i32, reply: Reply<Result<(), EngineError>> },
    Refresh { reply: Reply<()> },
    Change { output: String, request: Request, reply: Reply<Result<(), EngineError>> },
}

/// A change to one of Plasma's per-screen controls (REQ-MON-007).
#[derive(Debug, Clone, Copy)]
enum Request {
    /// Software brightness (or the backlight), percent.
    Software(i32),
    HdrPeak(i32),
    HdrNormal(i32),
    Hdr(bool),
}

/// Sends requests to the engine. Each method returns once the engine has
/// handled the request and published the document it leads to.
#[derive(Clone)]
pub struct EngineHandle {
    commands: mpsc::UnboundedSender<Command>,
}

impl EngineHandle {
    /// Sets one screen's main slider (REQ-MON-004).
    pub async fn set_level(&self, output: &str, level: i32) -> Result<(), EngineError> {
        self.ask(|reply| Command::SetLevel { output: output.to_owned(), level, reply }).await.and_then(|r| r)
    }

    /// Starts a drag of the All monitors slider (AC-MON-005.6, .7).
    pub async fn begin_all_drag(&self) {
        let _ = self.ask(|reply| Command::BeginAllDrag { reply }).await;
    }

    /// Moves the All monitors slider, starting a drag if none runs.
    pub async fn set_all_level(&self, level: i32) -> Result<(), EngineError> {
        self.ask(|reply| Command::SetAllLevel { level, reply }).await.and_then(|r| r)
    }

    /// Reads every DDC/CI screen's brightness again, in the background
    /// (AC-MON-006.3).
    pub async fn refresh(&self) {
        let _ = self.ask(|reply| Command::Refresh { reply }).await;
    }

    /// Sets software brightness (or the backlight) to a percent 0–100, with
    /// no range applied (REQ-MON-007).
    pub async fn set_software(&self, output: &str, percent: i32) -> Result<(), EngineError> {
        self.change(output, Request::Software(percent)).await
    }

    /// Sets HDR peak brightness, lowering HDR normal brightness to it when
    /// that is higher (AC-MON-007.2, .4).
    pub async fn set_hdr_peak(&self, output: &str, nits: i32) -> Result<(), EngineError> {
        self.change(output, Request::HdrPeak(nits)).await
    }

    /// Sets HDR normal brightness (AC-MON-007.2).
    pub async fn set_hdr_normal(&self, output: &str, nits: i32) -> Result<(), EngineError> {
        self.change(output, Request::HdrNormal(nits)).await
    }

    /// Turns HDR on or off (REQ-MON-007).
    pub async fn set_hdr(&self, output: &str, on: bool) -> Result<(), EngineError> {
        self.change(output, Request::Hdr(on)).await
    }

    /// Answers once Plasma has applied or refused the change and the
    /// document shows it.
    async fn change(&self, output: &str, request: Request) -> Result<(), EngineError> {
        self.ask(|reply| Command::Change { output: output.to_owned(), request, reply }).await.and_then(|r| r)
    }

    async fn ask<T>(&self, command: impl FnOnce(Reply<T>) -> Command) -> Result<T, EngineError> {
        let (reply, answer) = oneshot::channel();
        self.commands.send(command(reply)).map_err(|_| EngineError::Stopped)?;
        answer.await.map_err(|_| EngineError::Stopped)
    }
}

/// Starts the engine on the current tokio runtime: [`prepare`], then
/// [`Starter::start`].
pub fn start(
    plasma: Arc<dyn Plasma>,
    ddc: Arc<dyn DdcBackend>,
    config_dir: PathBuf,
) -> (EngineHandle, watch::Receiver<String>) {
    let (handle, state, starter) = prepare(plasma, ddc, config_dir);
    starter.start();
    (handle, state)
}

/// The engine before it runs: its handle takes requests, which wait, and
/// the receiver carries the document, in which every screen but a laptop
/// panel is `detecting`. Nothing is detected or saved until
/// [`Starter::start`], so a service that can't take its bus name never
/// touches a display or the settings.
pub fn prepare(
    plasma: Arc<dyn Plasma>,
    ddc: Arc<dyn DdcBackend>,
    config_dir: PathBuf,
) -> (EngineHandle, watch::Receiver<String>, Starter) {
    let (commands_tx, commands) = mpsc::unbounded_channel();
    let (events_tx, events) = mpsc::unbounded_channel();
    let (applied_tx, applied) = mpsc::unbounded_channel();
    let (detected_tx, detected) = mpsc::unbounded_channel();
    let settings = settings::load(&config_dir);
    let screens_rx = plasma.screens();
    let screens = screens_rx.borrow().clone();
    let mut engine = Engine {
        plasma,
        ddc,
        config_dir,
        settings,
        screens,
        displays: Vec::new(),
        pairings: BTreeMap::new(),
        workers: BTreeMap::new(),
        ddc_values: BTreeMap::new(),
        written_since_refresh: BTreeSet::new(),
        states: BTreeMap::new(),
        drag: None,
        queued: BTreeMap::new(),
        next_request: 0,
        detecting: true,
        generation: 0,
        job_running: false,
        events_tx,
        applied_tx,
        detected_tx,
        state_tx: watch::Sender::new(String::new()),
    };
    // A laptop panel's level is known before detection ends.
    engine.sync_screens();
    engine.publish();
    let state = engine.state_tx.subscribe();
    let starter = Starter { engine, screens_rx, commands, events, applied, detected };
    (EngineHandle { commands: commands_tx }, state, starter)
}

/// Starts a prepared engine.
pub struct Starter {
    engine: Engine,
    screens_rx: watch::Receiver<Vec<PlasmaScreen>>,
    commands: mpsc::UnboundedReceiver<Command>,
    events: mpsc::UnboundedReceiver<WorkerEvent>,
    applied: mpsc::UnboundedReceiver<Applied>,
    detected: mpsc::UnboundedReceiver<Detection>,
}

impl Starter {
    /// Runs the engine on the current tokio runtime: it serves requests
    /// until every handle is dropped, and detects the DDC/CI displays in
    /// the background once Plasma has screens and whenever a screen is
    /// added or removed (REQ-MON-002).
    pub fn start(self) {
        let Starter { engine, screens_rx, commands, events, applied, detected } = self;
        tokio::spawn(engine.run(screens_rx, commands, events, applied, detected));
    }
}

/// What the engine keeps of one screen.
struct ScreenState {
    kind: Kind,
    /// The bus of the display a `ddcci` screen's level comes from.
    bus: Option<u32>,
    /// The main slider's level (AC-MON-004.4).
    level: Option<u8>,
    /// The brightness `level` stands for: what the engine last sent, or the
    /// brightness it worked `level` out from. A brightness read or reported
    /// that equals it leaves `level` alone.
    basis: Option<u16>,
    /// The paired display failed a write and its retry (AC-MON-006.4).
    not_responding: bool,
    /// Brightness changes sent to Plasma and not yet answered.
    in_flight: u32,
}

/// A drag of the All monitors slider: the levels and the All monitors
/// level at its start.
struct Drag {
    start: Vec<(String, u8)>,
    start_all: u8,
}

/// A usable display's handle, or why it couldn't be opened, by bus.
type Opened = (u32, Result<Box<dyn DdcHandle>, DdcError>);

/// What one detection found: the displays, and a handle for each usable
/// one, or why it couldn't be opened.
struct Detection {
    /// The detection's number: one older than the engine's latest is
    /// dropped.
    generation: u64,
    displays: Vec<DdcDisplay>,
    handles: Vec<Opened>,
}

/// Plasma's answer to a change.
struct Applied {
    output: String,
    result: Result<(), PlasmaError>,
    /// A request waiting for the answer; `None` for a level's brightness,
    /// which counts as in flight.
    request: Option<Pending>,
}

/// A `Change` request Plasma hasn't answered yet.
struct Pending {
    /// The request's number, for `Engine::queued`.
    id: u64,
    /// HDR goes from on to off on a `ddcci` screen with Plasma's DDC/CI switch on:
    /// KWin then writes its own brightness to the monitor, so the engine
    /// sends the screen's DDC/CI value again (technical checks § 1).
    resend_ddc: bool,
    reply: Reply<Result<(), EngineError>>,
}

struct Engine {
    plasma: Arc<dyn Plasma>,
    ddc: Arc<dyn DdcBackend>,
    config_dir: PathBuf,
    settings: Settings,
    /// Plasma's screens, as last reported.
    screens: Vec<PlasmaScreen>,
    /// What detection found, usable or not.
    displays: Vec<DdcDisplay>,
    /// By output name.
    pairings: BTreeMap<String, Pairing>,
    /// One per usable display that could be opened, by bus.
    workers: BTreeMap<u32, Worker>,
    /// `(current, max)` per bus, as last read or written.
    ddc_values: BTreeMap<u32, (u16, u16)>,
    /// Buses written to since their last Refresh: a read then may have
    /// started before the write and is ignored.
    written_since_refresh: BTreeSet<u32>,
    /// By output name.
    states: BTreeMap<String, ScreenState>,
    drag: Option<Drag>,
    /// The changes of `Change` requests sent to Plasma and not yet
    /// answered, by output name, with their request's number: a request is
    /// checked against the screen as it will be once they apply.
    queued: BTreeMap<String, Vec<(u64, OutputChange)>>,
    /// The number of the next `Change` request.
    next_request: u64,
    /// A detection is wanted or running: every screen but a laptop panel
    /// is `detecting` (AC-MON-002.4).
    detecting: bool,
    /// The latest detection asked for.
    generation: u64,
    /// A detection job runs; only one runs at a time, as libddcutil's
    /// redetect closes every display open.
    job_running: bool,
    events_tx: mpsc::UnboundedSender<WorkerEvent>,
    applied_tx: mpsc::UnboundedSender<Applied>,
    detected_tx: mpsc::UnboundedSender<Detection>,
    state_tx: watch::Sender<String>,
}

impl Engine {
    async fn run(
        mut self,
        mut screens_rx: watch::Receiver<Vec<PlasmaScreen>>,
        mut commands: mpsc::UnboundedReceiver<Command>,
        mut events: mpsc::UnboundedReceiver<WorkerEvent>,
        mut applied: mpsc::UnboundedReceiver<Applied>,
        mut detected: mpsc::UnboundedReceiver<Detection>,
    ) {
        // Screens reported between `prepare` and now count as at start.
        let latest = screens_rx.borrow_and_update().clone();
        if latest != self.screens {
            self.screens = latest;
            self.sync_screens();
        }
        self.start_detection();
        self.publish();
        let mut plasma_open = true;
        loop {
            tokio::select! {
                command = commands.recv() => match command {
                    Some(command) => self.handle(command),
                    None => break,
                },
                Some(event) = events.recv() => self.on_worker_event(event),
                Some(applied) = applied.recv() => self.on_applied(applied),
                Some(detection) = detected.recv() => self.on_detected(detection),
                changed = screens_rx.changed(), if plasma_open => match changed {
                    Ok(()) => {
                        let screens = screens_rx.borrow_and_update().clone();
                        self.on_screens(screens);
                    }
                    Err(_) => plasma_open = false,
                },
            }
            self.publish();
        }
        // Dropping a worker waits for its DDC/CI call (AC-MON-006.5).
        let workers = std::mem::take(&mut self.workers);
        tokio::task::spawn_blocking(move || drop(workers));
    }

    /// Asks for a detection (AC-MON-002.2): every screen but a laptop
    /// panel is `detecting` until it ends, the workers are stopped and the
    /// drag ends. A detection already running finishes first, and its
    /// result is dropped.
    fn start_detection(&mut self) {
        let outputs: Vec<&str> = self.screens.iter().map(|s| s.output.as_str()).collect();
        tracing::info!("screens: {}", outputs.join(", "));
        self.generation += 1;
        self.detecting = true;
        self.drag = None;
        self.pairings.clear();
        self.displays.clear();
        self.ddc_values.clear();
        self.written_since_refresh.clear();
        let workers: Vec<Worker> = std::mem::take(&mut self.workers).into_values().collect();
        self.sync_screens();
        if self.job_running {
            // Workers are only started by a detection's result, so none
            // run while a job does.
            debug_assert!(workers.is_empty());
            return;
        }
        self.spawn_job(workers, Vec::new());
    }

    /// Runs detection number `self.generation` off the runtime. `workers`
    /// and `stale` hold displays open, and libddcutil's redetect closes
    /// every open display under them: they are stopped first, the workers
    /// once they have sent their waiting value, so a level set just before
    /// a hotplug isn't lost.
    fn spawn_job(&mut self, workers: Vec<Worker>, stale: Vec<Box<dyn DdcHandle>>) {
        self.job_running = true;
        let generation = self.generation;
        let (ddc, detected) = (self.ddc.clone(), self.detected_tx.clone());
        tokio::spawn(async move {
            let found = tokio::task::spawn_blocking(move || {
                Worker::finish_all(workers);
                drop(stale);
                let displays = ddc.detect();
                let handles: Vec<_> = displays.iter().filter(|d| d.usable).map(|d| (d.bus, ddc.open(d.bus))).collect();
                (displays, handles)
            })
            .await;
            let (displays, handles) = found.unwrap_or_else(|err| {
                tracing::error!("DDC/CI detection failed: {err}");
                (Vec::new(), Vec::new())
            });
            // The engine is gone only while the service shuts down.
            let _ = detected.send(Detection { generation, displays, handles });
        });
    }

    /// Takes a detection's result: opens a worker for each usable display,
    /// pairs the displays with the screens and saves the pairings. A result
    /// a newer detection has overtaken is dropped, and that detection
    /// starts.
    fn on_detected(&mut self, detection: Detection) {
        self.job_running = false;
        let Detection { generation, displays, handles } = detection;
        if generation != self.generation {
            tracing::debug!("detection {generation} overtaken by {}", self.generation);
            let stale = handles.into_iter().filter_map(|(_, handle)| handle.ok()).collect();
            self.spawn_job(Vec::new(), stale);
            return;
        }
        for found in &displays {
            tracing::info!("{}", display_line(found));
            if found.usable {
                self.ddc_values.insert(found.bus, (found.brightness, found.max_brightness));
            }
        }
        for (bus, handle) in handles {
            match handle {
                Ok(handle) => {
                    self.workers.insert(bus, Worker::spawn(bus, handle, self.events_tx.clone()));
                }
                Err(err) => tracing::warn!("/dev/i2c-{bus}: cannot open: {err}"),
            }
        }
        self.displays = displays;
        self.detecting = false;
        self.drag = None;
        self.pair(true);
        self.sync_screens();
    }

    /// Whether `output` waits for detection to know its kind.
    fn is_detecting(&self, output: &str) -> bool {
        self.detecting && self.screens.iter().any(|s| s.output == output && !s.is_panel)
    }

    /// Pairs the screens with the displays found (REQ-MON-003); with
    /// `remember`, saves the pairings (AC-MON-003.8).
    fn pair(&mut self, remember: bool) {
        let screen_ids: Vec<ScreenId> = self
            .screens
            .iter()
            .map(|s| ScreenId { output: s.output.clone(), edid_hash: s.edid_hash.clone(), is_panel: s.is_panel })
            .collect();
        let display_ids: Vec<DisplayId> = self
            .displays
            .iter()
            .map(|d| DisplayId {
                bus: d.bus,
                edid_hash: d.edid_hash.clone(),
                connector: d.connector.clone(),
                usable: d.usable,
            })
            .collect();
        let memory: BTreeMap<String, PairingMemory> = self
            .settings
            .screens
            .iter()
            .filter_map(|(output, s)| s.pairing.clone().map(|p| (output.clone(), p)))
            .collect();
        let pairings = pairing::pair(&screen_ids, &display_ids, &memory);
        let mut changed = false;
        for p in &pairings {
            let usable = |bus| self.displays.iter().any(|d| d.bus == bus && d.usable);
            match p.bus {
                Some(bus) if !usable(bus) => tracing::info!(
                    "pairing {} ↔ i2c-{bus} ({}, unusable: software brightness)",
                    p.output,
                    p.rule.as_str()
                ),
                Some(bus) => tracing::info!("pairing {} ↔ i2c-{bus} ({})", p.output, p.rule.as_str()),
                None => tracing::info!("pairing {}: {}", p.output, p.rule.as_str()),
            }
            if !remember {
                continue;
            }
            let old = memory.get(&p.output);
            if let Some(new) = pairing::memory_for(p, &display_ids, old)
                && old != Some(&new)
            {
                self.settings.screens.entry(p.output.clone()).or_default().pairing = Some(new);
                changed = true;
            }
        }
        if changed && let Err(err) = settings::save(&self.config_dir, &self.settings) {
            tracing::error!("cannot save the pairings to {}: {err}", self.config_dir.display());
        }
        self.pairings = pairings.into_iter().map(|p| (p.output.clone(), p)).collect();
    }

    fn kind_of(&self, screen: &PlasmaScreen) -> Kind {
        if screen.is_panel {
            Kind::Backlight
        } else if self.ddc_bus(&screen.output).is_some() {
            Kind::Ddcci
        } else {
            Kind::Software
        }
    }

    /// The bus of the display driving `output`, if it has a worker.
    fn ddc_bus(&self, output: &str) -> Option<u32> {
        self.pairings.get(output).and_then(Pairing::ddc_bus).filter(|bus| self.workers.contains_key(bus))
    }

    fn range(&self, output: &str) -> Range {
        self.settings.screens.get(output).map_or(Range::DEFAULT, |s| s.range)
    }

    /// Brings the screen states in line with Plasma's screens: new screens
    /// and screens whose kind or display changed get their level from their
    /// brightness; Plasma's brightness, when it differs from what the
    /// engine sent and nothing is in flight, moves the level of a
    /// `software` or `backlight` screen (AC-MON-004.4).
    fn sync_screens(&mut self) {
        let mut states = std::mem::take(&mut self.states);
        for screen in &self.screens {
            let kind = self.kind_of(screen);
            let bus = self.ddc_bus(&screen.output);
            let range = self.range(&screen.output);
            let fresh = || {
                let ddc_value = bus.and_then(|bus| self.ddc_values.get(&bus).copied());
                let basis = match kind {
                    Kind::Ddcci => ddc_value.map(|(value, _)| value),
                    Kind::Backlight | Kind::Software => screen.brightness_percent.map(u16::from),
                };
                ScreenState {
                    kind,
                    bus,
                    level: doc::brightness_level(kind, ddc_value, screen, range),
                    basis,
                    not_responding: false,
                    in_flight: 0,
                }
            };
            match states.get_mut(&screen.output) {
                Some(state) if state.kind == kind && state.bus == bus => {
                    let reported = screen.brightness_percent.map(u16::from);
                    if kind != Kind::Ddcci && state.in_flight == 0 && reported != state.basis {
                        state.level = doc::brightness_level(kind, None, screen, range);
                        state.basis = reported;
                    }
                }
                _ => {
                    states.insert(screen.output.clone(), fresh());
                }
            }
        }
        states.retain(|output, _| self.screens.iter().any(|s| s.output == *output));
        self.states = states;
    }

    /// Handles a request and publishes the document it leads to before
    /// answering, so a caller reading the document after the answer sees
    /// the change.
    fn handle(&mut self, command: Command) {
        match command {
            Command::SetLevel { output, level, reply } => {
                let result = self.set_level(&output, level);
                self.publish();
                let _ = reply.send(result);
            }
            Command::BeginAllDrag { reply } => {
                self.begin_drag();
                let _ = reply.send(());
            }
            Command::SetAllLevel { level, reply } => {
                let result = self.set_all_level(level);
                self.publish();
                let _ = reply.send(result);
            }
            Command::Refresh { reply } => {
                self.refresh();
                let _ = reply.send(());
            }
            Command::Change { output, request, reply } => match self.check_request(&output, request) {
                Ok(changes) => {
                    let resend_ddc = matches!(request, Request::Hdr(false))
                        && self.ddc_bus(&output).is_some()
                        && self.projected(&output).is_some_and(|s| s.hdr_on && s.ddc_ci_allowed == Some(true));
                    let id = self.next_request;
                    self.next_request += 1;
                    self.send_changes(output, changes, Pending { id, resend_ddc, reply });
                }
                Err(err) => {
                    let _ = reply.send(Err(err));
                }
            },
        }
    }

    /// The changes that carry out `request`, in order, or why it is
    /// refused (AC-MON-007.2, .3, .4).
    fn check_request(&self, output: &str, request: Request) -> Result<Vec<OutputChange>, EngineError> {
        let screen = &self.projected(output).ok_or_else(|| EngineError::NoScreen(output.to_owned()))?;
        let nits = |value: i32| u32::try_from(value).map_err(|_| EngineError::OutOfRange);
        let hdr_on = || match (screen.hdr_supported, screen.hdr_on) {
            (false, _) => Err(EngineError::NoHdr(output.to_owned())),
            (true, false) => Err(EngineError::HdrOff(output.to_owned())),
            (true, true) => Ok(()),
        };
        match request {
            Request::Software(percent) => {
                if screen.brightness_percent.is_none() {
                    return Err(EngineError::NoBrightness(output.to_owned()));
                }
                let percent = u8::try_from(percent).ok().filter(|&p| p <= 100).ok_or(EngineError::OutOfRange)?;
                Ok(vec![OutputChange::Brightness(percent)])
            }
            Request::Hdr(on) => {
                if !screen.hdr_supported {
                    return Err(EngineError::NoHdr(output.to_owned()));
                }
                Ok(vec![OutputChange::Hdr(on)])
            }
            Request::HdrPeak(value) => {
                hdr_on()?;
                let peak = nits(value).ok().filter(|n| PEAK_NITS.contains(n)).ok_or(EngineError::OutOfRange)?;
                let mut changes = Vec::new();
                if screen.sdr_brightness_nits.is_some_and(|normal| normal > peak) {
                    changes.push(OutputChange::SdrBrightness(peak));
                }
                changes.push(OutputChange::PeakOverride(Some(peak)));
                Ok(changes)
            }
            Request::HdrNormal(value) => {
                hdr_on()?;
                let normal = nits(value)
                    .ok()
                    .filter(|n| plasma::normal_nits_range(screen).contains(n))
                    .ok_or(EngineError::OutOfRange)?;
                Ok(vec![OutputChange::SdrBrightness(normal)])
            }
        }
    }

    /// The screen as Plasma reported it, with the changes queued for it
    /// applied.
    fn projected(&self, output: &str) -> Option<PlasmaScreen> {
        let mut screen = self.screens.iter().find(|s| s.output == output)?.clone();
        for (_, change) in self.queued.get(output).into_iter().flatten() {
            screen.apply(*change);
        }
        Some(screen)
    }

    /// Queues `changes` with Plasma, all at once and in order, so no other
    /// request's change lands between them, and answers `pending` through
    /// [`Engine::on_applied`] with the first refusal, if any.
    fn send_changes(&mut self, output: String, changes: Vec<OutputChange>, pending: Pending) {
        let answers: Vec<_> = changes.iter().map(|&change| self.plasma.apply(&output, change)).collect();
        let queued = self.queued.entry(output.clone()).or_default();
        queued.extend(changes.into_iter().map(|change| (pending.id, change)));
        let applied = self.applied_tx.clone();
        tokio::spawn(async move {
            let mut result = Ok(());
            for answer in answers {
                let answer = answer.await.unwrap_or(Err(PlasmaError::Gone));
                if result.is_ok() {
                    result = answer;
                }
            }
            let _ = applied.send(Applied { output, result, request: Some(pending) });
        });
    }

    fn set_level(&mut self, output: &str, level: i32) -> Result<(), EngineError> {
        let state = self.states.get(output).ok_or_else(|| EngineError::NoScreen(output.to_owned()))?;
        let level = u8::try_from(level).ok().filter(|&l| l <= 100).ok_or(EngineError::BadLevel)?;
        if self.is_detecting(output) {
            return Err(EngineError::Detecting(output.to_owned()));
        }
        if state.level.is_none() {
            return Err(EngineError::NoBrightness(output.to_owned()));
        }
        self.drag = None;
        self.apply_level(output, level);
        Ok(())
    }

    /// Sets a screen's level and sends what it stands for to the screen.
    fn apply_level(&mut self, output: &str, level: u8) {
        let range = self.range(output);
        let Some(state) = self.states.get_mut(output) else { return };
        state.level = Some(level);
        match state.kind {
            Kind::Ddcci => {
                let Some(bus) = self.pairings.get(output).and_then(Pairing::ddc_bus) else { return };
                let (Some(worker), Some(&(_, max))) = (self.workers.get(&bus), self.ddc_values.get(&bus)) else {
                    return;
                };
                let value = levels::level_to_value(level, range, max);
                state.basis = Some(value);
                worker.write(value);
                self.written_since_refresh.insert(bus);
            }
            Kind::Backlight | Kind::Software => {
                // At most 100, so it fits.
                let percent = levels::level_to_value(level, range, 100) as u8;
                state.basis = Some(percent.into());
                state.in_flight += 1;
                let answer = self.plasma.apply(output, OutputChange::Brightness(percent));
                let (output, applied) = (output.to_owned(), self.applied_tx.clone());
                tokio::spawn(async move {
                    let result = answer.await.unwrap_or(Err(PlasmaError::Gone));
                    let _ = applied.send(Applied { output, result, request: None });
                });
            }
        }
    }

    /// The screens whose level is known, by output name; a screen still
    /// `detecting` has none.
    fn known_levels(&self) -> Vec<(String, u8)> {
        self.states
            .iter()
            .filter(|(output, _)| !self.is_detecting(output))
            .filter_map(|(output, s)| s.level.map(|l| (output.clone(), l)))
            .collect()
    }

    fn begin_drag(&mut self) {
        let start = self.known_levels();
        let levels: Vec<u8> = start.iter().map(|(_, l)| *l).collect();
        self.drag =
            levels::all_level(&levels, self.settings.difference_mode).map(|start_all| Drag { start, start_all });
    }

    fn set_all_level(&mut self, level: i32) -> Result<(), EngineError> {
        let level = u8::try_from(level).ok().filter(|&l| l <= 100).ok_or(EngineError::BadLevel)?;
        if self.drag.is_none() {
            self.begin_drag();
        }
        let Some(drag) = &self.drag else { return Ok(()) };
        let start: Vec<u8> = drag.start.iter().map(|(_, l)| *l).collect();
        let new = levels::drag(&start, drag.start_all, level, self.settings.difference_mode);
        let outputs: Vec<String> = drag.start.iter().map(|(o, _)| o.clone()).collect();
        for (output, level) in outputs.iter().zip(new) {
            self.apply_level(output, level);
        }
        Ok(())
    }

    fn refresh(&mut self) {
        for output in self.states.keys() {
            if let Some(bus) = self.ddc_bus(output)
                && let Some(worker) = self.workers.get(&bus)
            {
                worker.refresh();
                self.written_since_refresh.remove(&bus);
            }
        }
    }

    /// The output of the `ddcci` screen `bus` drives.
    fn output_on(&self, bus: u32) -> Option<String> {
        self.states.keys().find(|output| self.ddc_bus(output) == Some(bus)).cloned()
    }

    fn on_worker_event(&mut self, event: WorkerEvent) {
        match event {
            WorkerEvent::Written { bus, value } => {
                if let Some(v) = self.ddc_values.get_mut(&bus) {
                    v.0 = value;
                }
                self.set_not_responding(bus, false);
            }
            WorkerEvent::Read { bus, value, max } => {
                self.set_not_responding(bus, false);
                if self.written_since_refresh.contains(&bus) {
                    // It may have read the value from before the write.
                    return;
                }
                self.ddc_values.insert(bus, (value, max));
                let Some(output) = self.output_on(bus) else { return };
                let range = self.range(&output);
                if let Some(state) = self.states.get_mut(&output)
                    && state.basis != Some(value)
                {
                    state.level = Some(levels::value_to_level(value, range, max));
                    state.basis = Some(value);
                }
            }
            WorkerEvent::WriteFailed { bus, error } => {
                tracing::warn!("{}: not responding over DDC/CI: {error}", self.name_on(bus));
                self.set_not_responding(bus, true);
            }
            WorkerEvent::ReadFailed { bus, error } => {
                tracing::warn!("{}: reading brightness over DDC/CI failed: {error}", self.name_on(bus));
            }
        }
    }

    /// The screen name of the screen `bus` drives, for the log (NF-2.4).
    fn name_on(&self, bus: u32) -> String {
        let Some(output) = self.output_on(bus) else { return doc::display_id(bus) };
        let user = self.settings.screens.get(&output).and_then(|s| s.name.clone()).filter(|n| !n.is_empty());
        let screen = self.screens.iter().find(|s| s.output == output);
        user.or_else(|| screen.map(doc::default_name)).unwrap_or(output)
    }

    fn set_not_responding(&mut self, bus: u32, on: bool) {
        if let Some(output) = self.output_on(bus)
            && let Some(state) = self.states.get_mut(&output)
        {
            state.not_responding = on;
        }
    }

    fn on_applied(&mut self, applied: Applied) {
        let Applied { output, result, request } = applied;
        if request.is_none()
            && let Some(state) = self.states.get_mut(&output)
        {
            state.in_flight = state.in_flight.saturating_sub(1);
        }
        if let Err(err) = &result {
            tracing::warn!("{output}: change failed: {err}");
        }
        // Plasma's screens show the change by the time it answers, but
        // their update may not have reached the engine yet.
        let latest = self.plasma.screens().borrow().clone();
        if latest != self.screens {
            self.on_screens(latest);
        } else {
            self.sync_screens();
        }
        let Some(Pending { id, resend_ddc, reply }) = request else { return };
        if let Some(queued) = self.queued.get_mut(&output) {
            queued.retain(|(request, _)| *request != id);
            if queued.is_empty() {
                self.queued.remove(&output);
            }
        }
        if resend_ddc && result.is_ok() {
            self.resend_ddc(&output);
        }
        self.publish();
        let _ = reply.send(result.map_err(|err| match err {
            PlasmaError::Refused(reason) => EngineError::Plasma(reason),
            other => EngineError::Plasma(other.to_string()),
        }));
    }

    /// Sends a `ddcci` screen's DDC/CI value to its display again: the
    /// value the engine last sent or read, which a write still on its way
    /// may not have made the display's yet.
    fn resend_ddc(&mut self, output: &str) {
        let Some(bus) = self.ddc_bus(output) else { return };
        let value = self.states.get(output).and_then(|s| s.basis);
        let (Some(worker), Some(value)) = (self.workers.get(&bus), value) else { return };
        tracing::info!("{}: HDR is off, sending DDC/CI brightness {value} again", self.name_on(bus));
        worker.write(value);
        self.written_since_refresh.insert(bus);
    }

    fn on_screens(&mut self, screens: Vec<PlasmaScreen>) {
        let outputs = |screens: &[PlasmaScreen]| screens.iter().map(|s| s.output.clone()).collect::<BTreeSet<_>>();
        let added_or_removed = outputs(&screens) != outputs(&self.screens);
        self.screens = screens;
        if added_or_removed {
            // Also ends the drag and syncs the screens.
            self.start_detection();
        } else {
            self.sync_screens();
        }
    }

    /// Sends the state document, if it changed.
    fn publish(&self) {
        let screens = self
            .screens
            .iter()
            .map(|screen| {
                let state = self.states.get(&screen.output);
                let detecting = self.detecting && !screen.is_panel;
                let kind = state.map_or_else(|| self.kind_of(screen), |s| s.kind);
                let display = (kind == Kind::Ddcci)
                    .then(|| self.ddc_bus(&screen.output))
                    .flatten()
                    .and_then(|bus| self.displays.iter().find(|d| d.bus == bus));
                ScreenView {
                    plasma: screen,
                    settings: self.settings.screens.get(&screen.output),
                    kind,
                    display,
                    level: state.and_then(|s| s.level).filter(|_| !detecting),
                    detecting,
                    warning: state.filter(|s| s.not_responding).map(|_| NOT_RESPONDING),
                }
            })
            .collect();
        let doc = doc::build(&View { settings: &self.settings, screens, displays: &self.displays }).to_string();
        self.state_tx.send_if_modified(|current| {
            let changed = *current != doc;
            if changed {
                *current = doc;
            }
            changed
        });
    }
}

/// A display's log line after detection (NF-2.3). The error of a display
/// that can't be opened for lack of permission names the README's section
/// (NF-4.3).
fn display_line(d: &DdcDisplay) -> String {
    let id = doc::display_id(d.bus);
    if !d.usable {
        return format!("display {id}: unusable ({})", d.error.as_deref().unwrap_or("no reason given"));
    }
    let connector = d.connector.as_deref().map_or_else(|| String::from("no connector"), |c| format!("connector {c}"));
    format!(
        "display {id}: {} {}, {connector}, usable, brightness {}/{}",
        d.mfg, d.model, d.brightness, d.max_brightness
    )
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use serde_json::Value;
    use tempfile::TempDir;

    use super::*;
    use crate::ddc::fake::{FakeDdc, FakeDisplay};
    use crate::levels::{DifferenceMode, Range};
    use crate::plasma::fake::FakePlasma;
    use crate::plasma::{OutputChange, PlasmaScreen};
    use crate::settings::{self, PairingMemory, ScreenSettings, Settings};

    const WAIT: Duration = Duration::from_secs(5);

    struct Rig {
        plasma: Arc<FakePlasma>,
        ddc: FakeDdc,
        engine: EngineHandle,
        state: watch::Receiver<String>,
        dir: TempDir,
    }

    /// The owner's machine: `DP-2` and `DP-3`, DDC/CI on buses 8 and 9.
    fn owners_machine() -> (Vec<PlasmaScreen>, Vec<FakeDisplay>) {
        (vec![PlasmaScreen::test("DP-2"), PlasmaScreen::test("DP-3")], vec![FakeDisplay::new(8), FakeDisplay::new(9)])
    }

    fn software(output: &str, percent: u8) -> PlasmaScreen {
        PlasmaScreen { brightness_percent: Some(percent), ..PlasmaScreen::test(output) }
    }

    fn with_range(settings: &mut Settings, output: &str, min: u8, max: u8) {
        let screen = ScreenSettings { range: Range::new(min, max).unwrap(), ..ScreenSettings::default() };
        settings.screens.insert(output.into(), screen);
    }

    /// Starts an engine and waits for detection to end.
    async fn rig(screens: Vec<PlasmaScreen>, displays: Vec<FakeDisplay>, settings: Settings) -> Rig {
        let dir = TempDir::new().unwrap();
        settings::save(dir.path(), &settings).unwrap();
        let plasma = Arc::new(FakePlasma::new(screens));
        let ddc = FakeDdc::new(displays);
        let (engine, state) = start(plasma.clone(), Arc::new(ddc.clone()), dir.path().to_owned());
        let mut rig = Rig { plasma, ddc, engine, state, dir };
        rig.doc_until(|doc| doc["screens"].as_array().unwrap().iter().all(|s| s["detecting"] == false)).await;
        rig
    }

    impl Rig {
        fn doc(&self) -> Value {
            serde_json::from_str(&self.state.borrow()).unwrap()
        }

        async fn doc_until(&mut self, pred: impl Fn(&Value) -> bool) -> Value {
            let found =
                tokio::time::timeout(WAIT, self.state.wait_for(|doc| pred(&serde_json::from_str(doc).unwrap())))
                    .await
                    .map(|found| found.map(|doc| doc.clone()));
            match found {
                Ok(Ok(doc)) => serde_json::from_str(&doc).unwrap(),
                _ => panic!("document never matched; last: {}", *self.state.borrow()),
            }
        }

        fn level(&self, output: &str) -> Value {
            let doc = self.doc();
            doc["screens"].as_array().unwrap().iter().find(|s| s["output"] == output).unwrap()["level"].clone()
        }

        /// Waits until the writes to `bus` end with `value`.
        async fn last_write(&self, bus: u32, value: u16) {
            eventually(|| self.ddc.writes(bus).last() == Some(&value), || format!("writes {:?}", self.ddc.writes(bus)))
                .await;
        }

        /// Waits until Plasma's last brightness change for `output` is
        /// `percent`.
        async fn last_applied(&self, output: &str, percent: u8) {
            let last = || {
                self.plasma
                    .applied()
                    .into_iter()
                    .rev()
                    .find(|(o, c)| o == output && matches!(c, OutputChange::Brightness(_)))
            };
            eventually(
                || last() == Some((output.to_owned(), OutputChange::Brightness(percent))),
                || format!("applied {:?}", self.plasma.applied()),
            )
            .await;
        }
    }

    async fn eventually(cond: impl Fn() -> bool, last: impl Fn() -> String) {
        let deadline = Instant::now() + WAIT;
        while !cond() {
            assert!(Instant::now() < deadline, "never happened; {}", last());
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    #[tokio::test]
    async fn pairs_and_publishes_at_start() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        let doc = rig.doc();
        let screens = doc["screens"].as_array().unwrap();
        assert_eq!(screens.len(), 2);
        for (screen, (output, id)) in screens.iter().zip([("DP-2", "i2c-8"), ("DP-3", "i2c-9")]) {
            assert_eq!(screen["output"], output);
            assert_eq!(screen["kind"], "ddcci");
            assert_eq!(screen["display"]["id"], id);
            assert_eq!(screen["level"], 50, "FakeDisplay starts at 50 of 100");
        }
        assert_eq!(doc["allLevel"], 50);
        assert_eq!(doc["displays"].as_array().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn ac_mon_004_1_ddcci_level_goes_to_worker() {
        let (screens, displays) = owners_machine();
        let mut settings = Settings::default();
        with_range(&mut settings, "DP-2", 10, 80);
        let rig = rig(screens, displays, settings).await;
        rig.engine.set_level("DP-2", 50).await.unwrap();
        rig.last_write(8, 45).await;
        assert_eq!(rig.level("DP-2"), 50);
        assert!(rig.ddc.writes(9).is_empty());
        assert!(rig.plasma.applied().is_empty(), "nothing goes to Plasma");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn document_published_before_answer() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        for level in 0..=100 {
            rig.engine.set_level("DP-2", level).await.unwrap();
            assert_eq!(rig.level("DP-2"), level, "the answer came before the document");
        }
    }

    #[tokio::test]
    async fn ac_mon_004_1_software_level_goes_to_plasma() {
        let (screens, _) = owners_machine();
        let rig = rig(screens, vec![], Settings::default()).await;
        assert_eq!(rig.doc()["screens"][0]["kind"], "software");
        rig.engine.set_level("DP-2", 50).await.unwrap();
        rig.last_applied("DP-2", 50).await;
        assert_eq!(rig.level("DP-2"), 50);
    }

    #[tokio::test]
    async fn ac_mon_004_5_backlight_level_zero() {
        let panel = PlasmaScreen { is_panel: true, ..software("eDP-1", 40) };
        let rig = rig(
            vec![panel],
            vec![FakeDisplay { connector: Some("eDP-1".into()), ..FakeDisplay::new(3) }],
            Settings::default(),
        )
        .await;
        assert_eq!(rig.doc()["screens"][0]["kind"], "backlight");
        assert_eq!(rig.level("eDP-1"), 40);
        rig.engine.set_level("eDP-1", 0).await.unwrap();
        rig.last_applied("eDP-1", 0).await;
        assert!(rig.ddc.writes(3).is_empty());
    }

    #[tokio::test]
    async fn ac_mon_004_2_ranges_apply_per_screen() {
        let (screens, displays) = owners_machine();
        let mut settings = Settings::default();
        with_range(&mut settings, "DP-2", 10, 80);
        with_range(&mut settings, "DP-3", 20, 60);
        let rig = rig(screens, displays, settings).await;
        rig.engine.set_level("DP-2", 40).await.unwrap();
        rig.engine.set_level("DP-3", 40).await.unwrap();
        rig.engine.begin_all_drag().await;
        rig.engine.set_all_level(60).await.unwrap();
        // Level 60: 10 + 60 × 0.7 = 52 on DP-2, 20 + 60 × 0.4 = 44 on DP-3.
        rig.last_write(8, 52).await;
        rig.last_write(9, 44).await;
    }

    #[tokio::test]
    async fn ac_mon_005_6_all_drag_keep_gap() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        rig.engine.set_level("DP-2", 30).await.unwrap();
        rig.engine.set_level("DP-3", 60).await.unwrap();
        assert_eq!(rig.doc()["allLevel"], 45);
        rig.engine.begin_all_drag().await;
        for (all, left, right) in [(55, 40, 70), (100, 85, 100), (45, 30, 60)] {
            rig.engine.set_all_level(all).await.unwrap();
            rig.last_write(8, left).await;
            rig.last_write(9, right).await;
            assert_eq!((rig.level("DP-2"), rig.level("DP-3")), (left.into(), right.into()));
        }
    }

    #[tokio::test]
    async fn set_all_level_without_begin_starts_a_drag() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        rig.engine.set_level("DP-2", 30).await.unwrap();
        rig.engine.set_level("DP-3", 60).await.unwrap();
        rig.engine.set_all_level(100).await.unwrap();
        rig.engine.set_all_level(45).await.unwrap();
        rig.last_write(8, 30).await;
        rig.last_write(9, 60).await;
    }

    #[tokio::test]
    async fn set_level_ends_drag() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        rig.engine.set_level("DP-2", 30).await.unwrap();
        rig.engine.set_level("DP-3", 60).await.unwrap();
        rig.engine.begin_all_drag().await;
        rig.engine.set_all_level(55).await.unwrap();
        rig.engine.set_level("DP-2", 10).await.unwrap();
        // A new drag from 10 and 70 (All monitors 40).
        rig.engine.set_all_level(50).await.unwrap();
        rig.last_write(8, 20).await;
        rig.last_write(9, 80).await;
    }

    #[tokio::test]
    async fn ac_mon_005_7_all_drag_match() {
        let (screens, displays) = owners_machine();
        let settings = Settings { difference_mode: DifferenceMode::MatchDimmest, ..Settings::default() };
        let rig = rig(screens, displays, settings).await;
        rig.engine.set_level("DP-2", 30).await.unwrap();
        rig.engine.set_level("DP-3", 60).await.unwrap();
        assert_eq!(rig.doc()["allLevel"], 30);
        rig.engine.begin_all_drag().await;
        rig.engine.set_all_level(70).await.unwrap();
        rig.last_write(8, 70).await;
        rig.last_write(9, 70).await;
    }

    #[tokio::test]
    async fn ac_mon_006_3_refresh_reads_values() {
        let (screens, displays) = owners_machine();
        let mut rig = rig(screens, displays, Settings::default()).await;
        rig.ddc.set_brightness(8, 70);
        assert_eq!(rig.level("DP-2"), 50, "no read without Refresh");
        rig.engine.refresh().await;
        rig.doc_until(|doc| doc["screens"][0]["level"] == 70).await;
        assert_eq!(rig.level("DP-3"), 50);
    }

    #[tokio::test]
    async fn read_of_the_value_sent_keeps_the_level() {
        let (screens, displays) = owners_machine();
        let mut settings = Settings::default();
        with_range(&mut settings, "DP-2", 10, 80);
        let rig = rig(screens, displays, settings).await;
        // Levels 1 and 2 both send 11.
        rig.engine.set_level("DP-2", 2).await.unwrap();
        rig.last_write(8, 11).await;
        rig.engine.refresh().await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(rig.level("DP-2"), 2);
    }

    #[tokio::test]
    async fn ac_mon_006_4_warning_set_and_cleared() {
        let (screens, displays) = owners_machine();
        let mut rig = rig(screens, displays, Settings::default()).await;
        assert_eq!(rig.doc()["screens"][0]["warning"], Value::Null);
        rig.ddc.fail_next_writes(8, 2);
        rig.engine.set_level("DP-2", 20).await.unwrap();
        rig.doc_until(|doc| doc["screens"][0]["warning"] == "Not responding over DDC/CI").await;
        assert_eq!(rig.doc()["screens"][1]["warning"], Value::Null);
        rig.engine.set_level("DP-2", 30).await.unwrap();
        rig.doc_until(|doc| doc["screens"][0]["warning"] == Value::Null).await;
    }

    #[tokio::test]
    async fn ac_mon_008_5_refusal_changes_nothing() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        let before = rig.state.borrow().clone();
        let err = rig.engine.set_level("HDMI-9", 10).await.unwrap_err();
        assert_eq!(err.to_string(), "No screen HDMI-9");
        let err = rig.engine.set_level("DP-2", 101).await.unwrap_err();
        assert_eq!(err.to_string(), "Level must be 0 to 100");
        assert_eq!(rig.engine.set_level("DP-2", -1).await, Err(EngineError::BadLevel));
        assert_eq!(rig.engine.set_all_level(101).await, Err(EngineError::BadLevel));
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(*rig.state.borrow(), before);
        assert!(rig.ddc.writes(8).is_empty() && rig.ddc.writes(9).is_empty());
    }

    #[tokio::test]
    async fn no_brightness_refused() {
        let dark = PlasmaScreen { brightness_percent: None, ..PlasmaScreen::test("DP-2") };
        let rig = rig(vec![dark], vec![], Settings::default()).await;
        assert_eq!(rig.level("DP-2"), Value::Null);
        let err = rig.engine.set_level("DP-2", 10).await.unwrap_err();
        assert_eq!(err.to_string(), "No brightness control on DP-2");
        rig.engine.set_all_level(10).await.unwrap();
        assert!(rig.plasma.applied().is_empty());
    }

    #[tokio::test]
    async fn screen_removed_during_drag() {
        let (screens, displays) = owners_machine();
        let mut rig = rig(screens, displays, Settings::default()).await;
        rig.engine.set_level("DP-3", 60).await.unwrap();
        rig.engine.begin_all_drag().await;
        rig.engine.set_all_level(60).await.unwrap();
        rig.plasma.set_screens(vec![PlasmaScreen::test("DP-3")]);
        rig.doc_until(|doc| doc["screens"].as_array().unwrap().len() == 1 && all_detected(doc)).await;
        // A new drag, from DP-3 alone at 65.
        rig.engine.set_all_level(80).await.unwrap();
        rig.last_write(9, 80).await;
        assert_eq!(rig.level("DP-3"), 80);
    }

    #[tokio::test]
    async fn pairing_memory_saved() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        let saved = settings::load(rig.dir.path());
        let memory = |output: &str| saved.screens.get(output).and_then(|s| s.pairing.clone());
        let expected = |bus| PairingMemory::Display { bus, edid_hash: FakeDisplay::new(bus).edid_hash, by_user: false };
        assert_eq!(memory("DP-2"), Some(expected(8)));
        assert_eq!(memory("DP-3"), Some(expected(9)));
    }

    #[tokio::test]
    async fn ac_mon_004_4_small_steps_move() {
        let mut settings = Settings::default();
        with_range(&mut settings, "DP-2", 10, 80);
        let rig = rig(vec![software("DP-2", 100)], vec![], settings).await;
        for (level, sent) in [(1, 11), (2, 11), (3, 12)] {
            rig.engine.set_level("DP-2", level).await.unwrap();
            rig.last_applied("DP-2", sent).await;
            tokio::time::sleep(Duration::from_millis(50)).await;
            assert_eq!(rig.level("DP-2"), level, "Plasma's echo of {sent} keeps the level");
        }
    }

    #[tokio::test]
    async fn plasma_change_from_elsewhere_moves_level() {
        let mut rig = rig(vec![software("DP-2", 40)], vec![], Settings::default()).await;
        assert_eq!(rig.level("DP-2"), 40);
        rig.plasma.set_screens(vec![software("DP-2", 70)]);
        rig.doc_until(|doc| doc["screens"][0]["level"] == 70).await;
    }

    #[tokio::test]
    async fn plasma_echo_keeps_drag() {
        let rig = rig(vec![software("DP-2", 30), software("DP-3", 60)], vec![], Settings::default()).await;
        rig.engine.begin_all_drag().await;
        rig.engine.set_all_level(0).await.unwrap();
        rig.last_applied("DP-2", 0).await;
        rig.last_applied("DP-3", 15).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        rig.engine.set_all_level(45).await.unwrap();
        rig.last_applied("DP-2", 30).await;
        rig.last_applied("DP-3", 60).await;
    }

    /// Starts an engine without waiting for detection.
    fn rig_now(screens: Vec<PlasmaScreen>, ddc: FakeDdc) -> Rig {
        let dir = TempDir::new().unwrap();
        let plasma = Arc::new(FakePlasma::new(screens));
        let (engine, state) = start(plasma.clone(), Arc::new(ddc.clone()), dir.path().to_owned());
        Rig { plasma, ddc, engine, state, dir }
    }

    fn all_detected(doc: &Value) -> bool {
        doc["screens"].as_array().unwrap().iter().all(|s| s["detecting"] == false)
    }

    fn screen<'a>(doc: &'a Value, output: &str) -> &'a Value {
        doc["screens"].as_array().unwrap().iter().find(|s| s["output"] == output).unwrap()
    }

    fn with_hdmi() -> Vec<PlasmaScreen> {
        vec![PlasmaScreen::test("DP-2"), PlasmaScreen::test("DP-3"), PlasmaScreen::test("HDMI-A-1")]
    }

    #[tokio::test]
    async fn ac_mon_002_4_answers_while_detecting() {
        let (screens, displays) = owners_machine();
        let ddc = FakeDdc::new(displays);
        ddc.set_detect_delay(Duration::from_secs(2));
        let mut rig = rig_now(screens, ddc);
        let answer = tokio::time::timeout(Duration::from_millis(100), rig.engine.set_level("DP-2", 10)).await;
        assert!(answer.is_ok(), "no answer while detecting");
        let doc = rig.doc();
        assert!(doc["screens"].as_array().unwrap().iter().all(|s| s["detecting"] == true && s["level"].is_null()));
        let doc = rig.doc_until(all_detected).await;
        assert_eq!(screen(&doc, "DP-2")["kind"], "ddcci");
        assert_eq!(screen(&doc, "DP-3")["level"], 50);
    }

    #[tokio::test]
    async fn ac_mon_002_4_set_level_refused_while_detecting() {
        let (screens, displays) = owners_machine();
        let ddc = FakeDdc::new(displays);
        ddc.set_detect_delay(Duration::from_millis(500));
        let rig = rig_now(screens, ddc);
        let err = rig.engine.set_level("DP-2", 10).await.unwrap_err();
        assert_eq!(err.to_string(), "Still looking for DDC/CI on DP-2");
        rig.engine.set_all_level(10).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(rig.plasma.applied().is_empty(), "no software brightness while detecting");
    }

    #[tokio::test]
    async fn ac_mon_002_2_redetect_on_screen_added() {
        let (screens, displays) = owners_machine();
        let mut rig = rig(screens, displays, Settings::default()).await;
        assert_eq!(rig.ddc.detect_count(), 1);
        rig.plasma.set_screens(with_hdmi());
        let ddc = rig.ddc.clone();
        eventually(|| ddc.detect_count() == 2, || format!("{} detections", ddc.detect_count())).await;
        let doc = rig.doc_until(|doc| doc["screens"].as_array().unwrap().len() == 3 && all_detected(doc)).await;
        assert_eq!(screen(&doc, "HDMI-A-1")["kind"], "software");
        assert_eq!(screen(&doc, "DP-3")["kind"], "ddcci");
    }

    #[tokio::test]
    async fn value_change_does_not_redetect() {
        let (screens, displays) = owners_machine();
        let mut rig = rig(screens, displays, Settings::default()).await;
        let dimmer =
            |output| PlasmaScreen { brightness_percent: Some(30), hdr_on: false, ..PlasmaScreen::test(output) };
        rig.plasma.set_screens(vec![dimmer("DP-2"), dimmer("DP-3")]);
        rig.doc_until(|doc| doc["screens"][0]["hdr"]["on"] == false).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(rig.ddc.detect_count(), 1);
        assert!(all_detected(&rig.doc()));
    }

    #[tokio::test]
    async fn stale_detection_dropped() {
        let (screens, displays) = owners_machine();
        let mut rig = rig(screens.clone(), displays, Settings::default()).await;
        rig.ddc.set_detect_delay(Duration::from_millis(300));
        // DP-3's monitor is off as HDMI-A-1 is plugged in.
        rig.ddc.set_displays(vec![FakeDisplay::new(8)]);
        rig.plasma.set_screens(with_hdmi());
        let ddc = rig.ddc.clone();
        eventually(|| ddc.detect_count() == 2, || format!("{} detections", ddc.detect_count())).await;
        // Back on, and HDMI-A-1 unplugged, before that detection ends.
        rig.ddc.set_displays(vec![FakeDisplay::new(8), FakeDisplay::new(9)]);
        rig.plasma.set_screens(screens);
        let doc = rig.doc_until(all_detected).await;
        assert_eq!(screen(&doc, "DP-3")["kind"], "ddcci", "the older detection's result was used");
        assert_eq!(rig.ddc.detect_count(), 3);
    }

    #[tokio::test]
    async fn display_returns_after_redetect() {
        let (screens, displays) = owners_machine();
        let mut rig = rig(screens.clone(), displays, Settings::default()).await;
        // DP-3 stays listed but its display stops answering; a hotplug
        // elsewhere detects again.
        rig.ddc.set_displays(vec![FakeDisplay::new(8), FakeDisplay { usable: false, ..FakeDisplay::new(9) }]);
        rig.plasma.set_screens(with_hdmi());
        let doc = rig.doc_until(|doc| doc["screens"].as_array().unwrap().len() == 3 && all_detected(doc)).await;
        assert_eq!(screen(&doc, "DP-3")["kind"], "software");
        assert_eq!(screen(&doc, "DP-2")["kind"], "ddcci");
        rig.ddc.set_displays(vec![FakeDisplay::new(8), FakeDisplay::new(9)]);
        rig.plasma.set_screens(screens);
        let doc = rig.doc_until(|doc| doc["screens"].as_array().unwrap().len() == 2 && all_detected(doc)).await;
        assert_eq!(screen(&doc, "DP-3")["kind"], "ddcci");
        assert_eq!(screen(&doc, "DP-3")["display"]["id"], "i2c-9");
        rig.engine.set_level("DP-3", 20).await.unwrap();
        rig.last_write(9, 20).await;
    }

    #[tokio::test]
    async fn workers_stopped_before_redetect() {
        let (screens, displays) = owners_machine();
        let mut rig = rig(screens, displays, Settings::default()).await;
        rig.plasma.set_screens(with_hdmi());
        let doc = rig.doc_until(|doc| doc["screens"].as_array().unwrap().len() == 3 && all_detected(doc)).await;
        // FakeDdc panics on detect with a handle open: the old workers' were.
        assert_eq!(screen(&doc, "DP-2")["kind"], "ddcci");
        assert_eq!(screen(&doc, "DP-3")["kind"], "ddcci");
        rig.engine.set_level("DP-2", 20).await.unwrap();
        rig.engine.set_level("DP-3", 30).await.unwrap();
        rig.last_write(8, 20).await;
        rig.last_write(9, 30).await;
    }

    #[tokio::test]
    async fn screen_added_mid_drag() {
        let (screens, displays) = owners_machine();
        let mut rig = rig(screens, displays, Settings::default()).await;
        rig.engine.set_level("DP-2", 30).await.unwrap();
        rig.engine.set_level("DP-3", 60).await.unwrap();
        rig.engine.begin_all_drag().await;
        rig.engine.set_all_level(55).await.unwrap();
        rig.last_write(8, 40).await;
        rig.last_write(9, 70).await;
        rig.plasma.set_screens(with_hdmi());
        let doc = rig.doc_until(|doc| doc["screens"].as_array().unwrap().len() == 3 && all_detected(doc)).await;
        assert_eq!(
            (screen(&doc, "DP-2")["level"].clone(), screen(&doc, "DP-3")["level"].clone()),
            (40.into(), 70.into())
        );
        // The drag ended: a new one starts from 40, 70 and 70 (All
        // monitors 60); the old one, from 30 and 60, would send 55 and 85.
        rig.engine.set_level("HDMI-A-1", 70).await.unwrap();
        rig.engine.set_all_level(70).await.unwrap();
        rig.last_write(8, 50).await;
        rig.last_write(9, 80).await;
        rig.last_applied("HDMI-A-1", 80).await;
    }

    #[tokio::test]
    async fn level_set_before_hotplug_is_kept() {
        let (screens, _) = owners_machine();
        let slow = |bus| FakeDisplay { write_delay: Duration::from_millis(200), ..FakeDisplay::new(bus) };
        let mut rig = rig(screens, vec![slow(8), slow(9)], Settings::default()).await;
        rig.engine.set_level("DP-2", 20).await.unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
        // 20 is being written; 30 waits.
        rig.engine.set_level("DP-2", 30).await.unwrap();
        rig.plasma.set_screens(with_hdmi());
        let doc = rig.doc_until(|doc| doc["screens"].as_array().unwrap().len() == 3 && all_detected(doc)).await;
        assert_eq!(rig.ddc.writes(8), [20, 30]);
        assert_eq!(screen(&doc, "DP-2")["level"], 30);
    }

    #[tokio::test]
    async fn reordered_screens_do_not_redetect() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        rig.plasma.set_screens(vec![PlasmaScreen::test("DP-3"), PlasmaScreen::test("DP-2")]);
        // The document sorts screens, so nothing there shows the new order.
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(rig.ddc.detect_count(), 1);
        assert!(all_detected(&rig.doc()));
    }

    #[tokio::test]
    async fn displays_cleared_while_detecting() {
        let (screens, displays) = owners_machine();
        let mut rig = rig(screens, displays, Settings::default()).await;
        assert_eq!(rig.doc()["displays"].as_array().unwrap().len(), 2);
        rig.ddc.set_detect_delay(Duration::from_millis(300));
        rig.plasma.set_screens(with_hdmi());
        let doc = rig.doc_until(|doc| doc["screens"][0]["detecting"] == true).await;
        assert_eq!(doc["displays"], serde_json::json!([]));
        let doc = rig.doc_until(all_detected).await;
        assert_eq!(doc["displays"].as_array().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn ac_mon_002_2_detects_at_start_without_screens() {
        let (screens, displays) = owners_machine();
        let mut rig = rig_now(vec![], FakeDdc::new(displays));
        rig.doc_until(|doc| doc["displays"].as_array().unwrap().len() == 2).await;
        assert_eq!(rig.ddc.detect_count(), 1);
        // Screens appearing are screens added.
        rig.plasma.set_screens(screens);
        let doc = rig.doc_until(|doc| doc["screens"].as_array().unwrap().len() == 2 && all_detected(doc)).await;
        assert_eq!(screen(&doc, "DP-2")["kind"], "ddcci");
        assert_eq!(rig.ddc.detect_count(), 2);
    }

    #[tokio::test]
    async fn ac_mon_002_5_permission_error_is_software() {
        let (screens, _) = owners_machine();
        let denied =
            FakeDisplay { usable: false, error: Some(String::from("Permission denied")), ..FakeDisplay::new(8) };
        let rig = rig(screens, vec![denied, FakeDisplay::new(9)], Settings::default()).await;
        let doc = rig.doc();
        assert_eq!(screen(&doc, "DP-2")["kind"], "software");
        assert_eq!(screen(&doc, "DP-3")["kind"], "ddcci");
        rig.engine.set_level("DP-2", 40).await.unwrap();
        rig.last_applied("DP-2", 40).await;
    }

    type LogBuffer = Arc<std::sync::Mutex<Vec<u8>>>;

    thread_local! {
        /// Where this thread's log lines go, while a test captures them.
        static CAPTURE: std::cell::RefCell<Option<LogBuffer>> = const { std::cell::RefCell::new(None) };
    }

    /// Writes a log line to the thread's capture buffer, if any.
    struct ThreadWriter;

    impl std::io::Write for ThreadWriter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            CAPTURE.with_borrow(|capture| {
                if let Some(capture) = capture {
                    capture.lock().unwrap().extend_from_slice(buf);
                }
            });
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// Captures the log lines written on this thread from now on. One
    /// subscriber for the whole test run: `tracing` caches which log lines
    /// are wanted, process-wide, and a subscriber per test races with tests
    /// running alongside.
    fn capture_log() -> LogBuffer {
        static INSTALL: std::sync::Once = std::sync::Once::new();
        INSTALL.call_once(|| {
            let subscriber = tracing_subscriber::fmt()
                .with_writer(|| ThreadWriter)
                .with_ansi(false)
                .without_time()
                .with_target(false)
                .finish();
            tracing::subscriber::set_global_default(subscriber).expect("no other global subscriber in tests");
        });
        let buffer = LogBuffer::default();
        CAPTURE.with_borrow_mut(|capture| *capture = Some(buffer.clone()));
        buffer
    }

    /// The engine runs on the test's thread (a current-thread runtime), so
    /// its log lines are captured.
    #[tokio::test]
    async fn ac_mon_003_7_pairing_logged() {
        let log = capture_log();
        let panel = PlasmaScreen { is_panel: true, ..software("eDP-1", 40) };
        let screens = vec![PlasmaScreen::test("DP-2"), PlasmaScreen::test("DP-3"), panel];
        let displays = vec![
            FakeDisplay { brightness: 40, ..FakeDisplay::new(8) },
            FakeDisplay { usable: false, error: Some(String::from("no reply")), ..FakeDisplay::new(9) },
            FakeDisplay { connector: Some(String::from("HDMI-A-1")), ..FakeDisplay::new(10) },
        ];
        let _rig = rig(screens, displays, Settings::default()).await;
        let log = String::from_utf8(log.lock().unwrap().clone()).unwrap();
        for line in [
            "screens: DP-2, DP-3, eDP-1",
            "display i2c-8: HKC S2741LM, no connector, usable, brightness 40/100",
            "display i2c-9: unusable (no reply)",
            "display i2c-10: HKC S2741LM, connector HDMI-A-1, usable, brightness 50/100",
            "pairing DP-2 ↔ i2c-8 (order)",
            "pairing DP-3 ↔ i2c-9 (order, unusable: software brightness)",
            "pairing eDP-1: panel",
        ] {
            assert!(log.contains(line), "no `{line}` in the log:\n{log}");
        }
    }

    /// An engine not yet running, for driving its methods by hand, with
    /// its settings folder.
    fn prepared(screens: Vec<PlasmaScreen>, displays: Vec<FakeDisplay>) -> (Starter, TempDir) {
        let dir = TempDir::new().unwrap();
        let plasma = Arc::new(FakePlasma::new(screens));
        let (_, _, starter) = prepare(plasma, Arc::new(FakeDdc::new(displays)), dir.path().to_owned());
        (starter, dir)
    }

    /// Runs one detection on an engine driven by hand.
    async fn detect(engine: &mut Engine, detected: &mut mpsc::UnboundedReceiver<Detection>) {
        engine.start_detection();
        engine.on_detected(detected.recv().await.unwrap());
    }

    #[tokio::test]
    async fn prepared_engine_waits_for_start() {
        let (screens, displays) = owners_machine();
        let dir = TempDir::new().unwrap();
        let plasma = Arc::new(FakePlasma::new(screens));
        let (engine, mut state, starter) = prepare(plasma, Arc::new(FakeDdc::new(displays)), dir.path().to_owned());
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(!dir.path().join(settings::FILE_NAME).exists(), "no detection, nothing saved");
        assert!(serde_json::from_str::<Value>(&state.borrow()).unwrap()["screens"][0]["detecting"] == true);
        starter.start();
        engine.refresh().await;
        tokio::time::timeout(WAIT, state.wait_for(|doc| doc.contains("i2c-8"))).await.unwrap().unwrap();
        assert!(settings::load(dir.path()).screens["DP-2"].pairing.is_some());
    }

    #[tokio::test]
    async fn read_overtaken_by_write_keeps_level() {
        let (screens, displays) = owners_machine();
        let (Starter { mut engine, mut detected, .. }, _dir) = prepared(screens, displays);
        detect(&mut engine, &mut detected).await;
        engine.refresh();
        engine.set_level("DP-2", 70).unwrap();
        // The read started before the write and reports the old value.
        engine.on_worker_event(WorkerEvent::Read { bus: 8, value: 50, max: 100 });
        assert_eq!(engine.states["DP-2"].level, Some(70));
        // A read after a later Refresh counts again.
        engine.refresh();
        engine.on_worker_event(WorkerEvent::Read { bus: 8, value: 30, max: 100 });
        assert_eq!(engine.states["DP-2"].level, Some(30));
    }

    #[tokio::test]
    async fn applied_before_screens_update_keeps_level() {
        let (Starter { mut engine, mut detected, .. }, _dir) = prepared(vec![software("DP-2", 40)], vec![]);
        detect(&mut engine, &mut detected).await;
        engine.set_level("DP-2", 70).unwrap();
        // Plasma answers before the engine has seen its new screens.
        engine.on_applied(Applied { output: String::from("DP-2"), result: Ok(()), request: None });
        assert_eq!(engine.states["DP-2"].level, Some(70));
    }

    #[tokio::test]
    async fn other_display_resets_level() {
        let (screens, _) = owners_machine();
        let displays = vec![FakeDisplay::new(8), FakeDisplay { brightness: 90, ..FakeDisplay::new(9) }];
        let (Starter { mut engine, mut detected, .. }, _dir) = prepared(screens, displays);
        detect(&mut engine, &mut detected).await;
        assert_eq!((engine.states["DP-2"].level, engine.states["DP-3"].level), (Some(50), Some(90)));
        engine.pairings.get_mut("DP-2").unwrap().bus = Some(9);
        engine.pairings.get_mut("DP-3").unwrap().bus = Some(8);
        engine.sync_screens();
        assert_eq!((engine.states["DP-2"].level, engine.states["DP-3"].level), (Some(90), Some(50)));
    }

    fn screen_doc(rig: &Rig, output: &str) -> Value {
        rig.doc()["screens"].as_array().unwrap().iter().find(|s| s["output"] == output).unwrap().clone()
    }

    #[tokio::test]
    async fn ac_mon_007_1_software_brightness() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        rig.engine.set_software("DP-2", 70).await.unwrap();
        assert_eq!(rig.plasma.applied(), [(String::from("DP-2"), OutputChange::Brightness(70))]);
        assert_eq!(screen_doc(&rig, "DP-2")["software"]["percent"], 70, "shown once applied");
        assert_eq!(rig.level("DP-2"), 50, "the DDC/CI level stays");
        assert!(rig.ddc.writes(8).is_empty());
    }

    #[tokio::test]
    async fn software_brightness_moves_software_level() {
        let (screens, _) = owners_machine();
        let mut settings = Settings::default();
        with_range(&mut settings, "DP-2", 10, 80);
        let rig = rig(screens, vec![], settings).await;
        rig.engine.set_software("DP-2", 45).await.unwrap();
        assert_eq!(rig.plasma.applied(), [(String::from("DP-2"), OutputChange::Brightness(45))], "no range applied");
        assert_eq!(rig.level("DP-2"), 50);
    }

    #[tokio::test]
    async fn ac_mon_007_1_hdr_peak() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        rig.engine.set_hdr_peak("DP-2", 600).await.unwrap();
        assert_eq!(rig.plasma.applied(), [(String::from("DP-2"), OutputChange::PeakOverride(Some(600)))]);
        let hdr = &screen_doc(&rig, "DP-2")["hdr"];
        assert_eq!((hdr["peak"].clone(), hdr["normalRange"].clone()), (600.into(), serde_json::json!([50, 600])));
    }

    #[tokio::test]
    async fn ac_mon_007_4_peak_below_normal_lowers_normal() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        rig.engine.set_hdr_normal("DP-2", 400).await.unwrap();
        rig.engine.set_hdr_peak("DP-2", 300).await.unwrap();
        assert_eq!(
            rig.plasma.applied(),
            [
                (String::from("DP-2"), OutputChange::SdrBrightness(400)),
                (String::from("DP-2"), OutputChange::SdrBrightness(300)),
                (String::from("DP-2"), OutputChange::PeakOverride(Some(300))),
            ]
        );
        let hdr = &screen_doc(&rig, "DP-2")["hdr"];
        assert_eq!((hdr["peak"].clone(), hdr["normal"].clone()), (300.into(), 300.into()));
    }

    #[tokio::test]
    async fn ac_mon_007_1_hdr_normal() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        rig.engine.set_hdr_normal("DP-2", 250).await.unwrap();
        assert_eq!(rig.plasma.applied(), [(String::from("DP-2"), OutputChange::SdrBrightness(250))]);
        assert_eq!(screen_doc(&rig, "DP-2")["hdr"]["normal"], 250);
    }

    #[tokio::test]
    async fn ac_mon_007_1_hdr_toggle() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        rig.engine.set_hdr("DP-3", false).await.unwrap();
        assert_eq!(screen_doc(&rig, "DP-3")["hdr"]["on"], false);
        rig.engine.set_hdr("DP-3", true).await.unwrap();
        assert_eq!(screen_doc(&rig, "DP-3")["hdr"]["on"], true);
        assert_eq!(
            rig.plasma.applied(),
            [(String::from("DP-3"), OutputChange::Hdr(false)), (String::from("DP-3"), OutputChange::Hdr(true))]
        );
    }

    #[tokio::test]
    async fn ac_mon_008_5_hdr_unsupported_refused() {
        let sdr = PlasmaScreen { hdr_supported: false, hdr_on: false, ..PlasmaScreen::test("DP-2") };
        let rig = rig(vec![sdr], vec![], Settings::default()).await;
        let before = rig.state.borrow().clone();
        for err in [
            rig.engine.set_hdr("DP-2", true).await,
            rig.engine.set_hdr_peak("DP-2", 600).await,
            rig.engine.set_hdr_normal("DP-2", 200).await,
        ] {
            assert_eq!(err.unwrap_err().to_string(), "DP-2 doesn't support HDR");
        }
        assert!(rig.plasma.applied().is_empty());
        assert_eq!(*rig.state.borrow(), before);
    }

    #[tokio::test]
    async fn ac_mon_008_5_hdr_off_refused() {
        let off = PlasmaScreen { hdr_on: false, ..PlasmaScreen::test("DP-2") };
        let rig = rig(vec![off], vec![], Settings::default()).await;
        for err in [rig.engine.set_hdr_peak("DP-2", 600).await, rig.engine.set_hdr_normal("DP-2", 200).await] {
            assert_eq!(err.unwrap_err().to_string(), "HDR is off on DP-2");
        }
        assert!(rig.plasma.applied().is_empty());
    }

    #[tokio::test]
    async fn ac_mon_007_2_out_of_range_refused() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        let before = rig.state.borrow().clone();
        for err in [
            rig.engine.set_hdr_peak("DP-2", 99).await,
            rig.engine.set_hdr_peak("DP-2", 2001).await,
            rig.engine.set_hdr_normal("DP-2", 49).await,
            rig.engine.set_hdr_normal("DP-2", 1406).await,
            rig.engine.set_software("DP-2", -1).await,
            rig.engine.set_software("DP-2", 101).await,
        ] {
            assert_eq!(err, Err(EngineError::OutOfRange));
        }
        assert_eq!(EngineError::OutOfRange.to_string(), "Out of range");
        assert!(rig.plasma.applied().is_empty());
        assert_eq!(*rig.state.borrow(), before);
        let err = rig.engine.set_hdr("HDMI-9", true).await.unwrap_err();
        assert_eq!(err.to_string(), "No screen HDMI-9");
    }

    #[tokio::test]
    async fn software_without_brightness_refused() {
        let dark = PlasmaScreen { brightness_percent: None, ..PlasmaScreen::test("DP-2") };
        let rig = rig(vec![dark], vec![], Settings::default()).await;
        let err = rig.engine.set_software("DP-2", 10).await.unwrap_err();
        assert_eq!(err.to_string(), "No brightness control on DP-2");
    }

    #[tokio::test]
    async fn plasma_refusal_is_returned() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        rig.plasma.refuse_next("nope");
        let err = rig.engine.set_hdr("DP-2", false).await.unwrap_err();
        assert_eq!(err, EngineError::Plasma(String::from("nope")));
        assert_eq!(err.to_string(), "nope");
        assert_eq!(screen_doc(&rig, "DP-2")["hdr"]["on"], true);
    }

    #[tokio::test]
    async fn via_ddc_ci_flag() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        assert_eq!(screen_doc(&rig, "DP-2")["software"]["viaDdcCi"], false, "HDR on");
        rig.engine.set_hdr("DP-2", false).await.unwrap();
        assert_eq!(screen_doc(&rig, "DP-2")["software"]["viaDdcCi"], true, "HDR off, switch on, ddcci");
    }

    #[tokio::test]
    async fn hdr_off_resends_ddc_level() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        rig.engine.set_level("DP-2", 30).await.unwrap();
        rig.last_write(8, 30).await;
        let writes = rig.ddc.writes(8).len();
        rig.engine.set_hdr("DP-2", false).await.unwrap();
        eventually(|| rig.ddc.writes(8).len() > writes, || format!("writes {:?}", rig.ddc.writes(8))).await;
        assert_eq!(rig.ddc.writes(8).last(), Some(&30));
        rig.engine.set_hdr("DP-2", true).await.unwrap();
        rig.engine.set_hdr("DP-3", false).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(rig.ddc.writes(8).len(), writes + 1, "only when HDR goes off");
        assert_eq!(rig.ddc.writes(9).len(), 1, "DP-3's value, sent again");
    }

    #[tokio::test]
    async fn hdr_off_without_plasma_ddc_ci_sends_nothing() {
        let screens = vec![PlasmaScreen { ddc_ci_allowed: Some(false), ..PlasmaScreen::test("DP-2") }];
        let rig = rig(screens, vec![FakeDisplay::new(8)], Settings::default()).await;
        rig.engine.set_hdr("DP-2", false).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(rig.ddc.writes(8).is_empty());
    }

    #[tokio::test]
    async fn changes_reach_plasma_in_request_order() {
        let (screens, displays) = owners_machine();
        let (Starter { mut engine, mut detected, .. }, _dir) = prepared(screens, displays);
        detect(&mut engine, &mut detected).await;
        let plasma = engine.plasma.clone();
        for percent in [40, 41] {
            let (reply, _) = oneshot::channel();
            engine.handle(Command::Change { output: String::from("DP-2"), request: Request::Software(percent), reply });
        }
        // Queued with Plasma as the engine handles each request, not later
        // from a task whose turn may come after the next request's.
        let applied: Vec<_> = plasma.screens().borrow()[0].brightness_percent.into_iter().collect();
        assert_eq!(applied, [41]);
    }

    /// Hands a `Change` request to an engine driven by hand; the receiver
    /// has its answer.
    fn change(engine: &mut Engine, output: &str, request: Request) -> oneshot::Receiver<Result<(), EngineError>> {
        let (reply, answer) = oneshot::channel();
        engine.handle(Command::Change { output: output.to_owned(), request, reply });
        answer
    }

    #[tokio::test]
    async fn hdr_off_resends_last_sent_level() {
        let (screens, displays) = owners_machine();
        let dir = TempDir::new().unwrap();
        let ddc = FakeDdc::new(displays);
        let plasma = Arc::new(FakePlasma::new(screens));
        let (_, _, starter) = prepare(plasma, Arc::new(ddc.clone()), dir.path().to_owned());
        let Starter { mut engine, mut detected, .. } = starter;
        detect(&mut engine, &mut detected).await;
        // The worker hasn't reported the write yet: the engine's last
        // DDC/CI value is still the one detection read.
        engine.set_level("DP-2", 30).unwrap();
        let (reply, _) = oneshot::channel();
        let pending = Pending { id: 0, resend_ddc: true, reply };
        engine.on_applied(Applied { output: String::from("DP-2"), result: Ok(()), request: Some(pending) });
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(ddc.writes(8).last(), Some(&30), "writes {:?}", ddc.writes(8));
    }

    #[tokio::test]
    async fn hdr_off_when_already_off_sends_nothing() {
        let screens = vec![PlasmaScreen { hdr_on: false, ..PlasmaScreen::test("DP-2") }];
        let rig = rig(screens, vec![FakeDisplay::new(8)], Settings::default()).await;
        rig.engine.set_hdr("DP-2", false).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(rig.ddc.writes(8).is_empty(), "writes {:?}", rig.ddc.writes(8));
    }

    #[tokio::test]
    async fn ac_mon_007_4_queued_peak_bounds_normal() {
        let dp2 = PlasmaScreen {
            sdr_brightness_nits: Some(500),
            peak_override_nits: Some(1000),
            ..PlasmaScreen::test("DP-2")
        };
        let (Starter { mut engine, mut detected, .. }, _dir) = prepared(vec![dp2], vec![]);
        detect(&mut engine, &mut detected).await;
        let _peak = change(&mut engine, "DP-2", Request::HdrPeak(300));
        // Plasma hasn't answered: the engine's screens still show peak 1000.
        let mut normal = change(&mut engine, "DP-2", Request::HdrNormal(400));
        assert_eq!(normal.try_recv(), Ok(Err(EngineError::OutOfRange)));
        let mut ok = change(&mut engine, "DP-2", Request::HdrNormal(250));
        assert!(ok.try_recv().is_err(), "accepted, waiting for Plasma");
    }

    #[tokio::test]
    async fn hdr_nits_refused_after_queued_hdr_off() {
        let (screens, _) = owners_machine();
        let (Starter { mut engine, mut detected, .. }, _dir) = prepared(screens, vec![]);
        detect(&mut engine, &mut detected).await;
        let _off = change(&mut engine, "DP-2", Request::Hdr(false));
        let mut peak = change(&mut engine, "DP-2", Request::HdrPeak(600));
        assert_eq!(peak.try_recv(), Ok(Err(EngineError::HdrOff(String::from("DP-2")))));
        let mut normal = change(&mut engine, "DP-2", Request::HdrNormal(200));
        assert_eq!(normal.try_recv(), Ok(Err(EngineError::HdrOff(String::from("DP-2")))));
    }

    #[tokio::test]
    async fn queued_changes_forgotten_once_answered() {
        let (screens, displays) = owners_machine();
        let rig = rig(screens, displays, Settings::default()).await;
        rig.engine.set_hdr("DP-2", false).await.unwrap();
        rig.engine.set_hdr("DP-2", true).await.unwrap();
        rig.engine.set_hdr_peak("DP-2", 600).await.unwrap();
        rig.plasma.refuse_next("nope");
        assert!(rig.engine.set_hdr("DP-2", false).await.is_err());
        rig.engine.set_hdr_normal("DP-2", 300).await.unwrap();
    }
}
