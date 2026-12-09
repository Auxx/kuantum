//! Plasma's screens over Wayland: binds `kde_output_device_registry_v2`,
//! collects each `kde_output_device_v2`'s events until `done` and publishes
//! the screens on a watch channel; applies changes through
//! `kde_output_management_v2`, one configuration per change. Only wiring:
//! the conversion and the checks live in [`super`], the ordering in
//! [`super::queue`].

use std::os::fd::OwnedFd;
use std::sync::Arc;
use std::thread;

use rustix::event::{EventfdFlags, PollFd, PollFlags};
use tokio::sync::{mpsc, oneshot, watch};
use wayland_client::DispatchError;
use wayland_client::backend::WaylandError;
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, event_created_child};

use self::protocols::device::kde_output_device_mode_v2::{self, KdeOutputDeviceModeV2};
use self::protocols::device::kde_output_device_registry_v2::{self, KdeOutputDeviceRegistryV2};
use self::protocols::device::kde_output_device_v2::{self, KdeOutputDeviceV2};
use self::protocols::management::kde_output_configuration_v2::{self, KdeOutputConfigurationV2};
use self::protocols::management::kde_output_management_v2::{self, KdeOutputManagementV2};
use super::queue::Queue;
use super::{
    DeviceBatch, OutputChange, Plasma, PlasmaError, PlasmaScreen, brightness_to_protocol, check_change, peak_overrides,
    screens_from_devices,
};

/// Client bindings generated from `protocols/`.
#[allow(dead_code, non_camel_case_types, non_upper_case_globals, unused_imports, missing_docs, clippy::all)]
mod protocols {
    pub mod device {
        use wayland_client;
        use wayland_client::protocol::*;

        pub mod __interfaces {
            use wayland_client::protocol::__interfaces::*;
            wayland_scanner::generate_interfaces!("protocols/kde-output-device-v2.xml");
        }
        use self::__interfaces::*;

        wayland_scanner::generate_client_code!("protocols/kde-output-device-v2.xml");
    }

    pub mod management {
        use super::device::*;
        use wayland_client;
        use wayland_client::protocol::*;

        pub mod __interfaces {
            use super::super::device::__interfaces::*;
            use wayland_client::protocol::__interfaces::*;
            wayland_scanner::generate_interfaces!("protocols/kde-output-management-v2.xml");
        }
        use self::__interfaces::*;

        wayland_scanner::generate_client_code!("protocols/kde-output-management-v2.xml");
    }
}

const REGISTRY: &str = "kde_output_device_registry_v2";
/// The highest registry version `protocols/` knows.
const REGISTRY_MAX: u32 = 26;
/// Below v21 devices are globals of their own, and binding the registry is
/// a protocol error.
const REGISTRY_MIN: u32 = 21;
const MANAGEMENT: &str = "kde_output_management_v2";
/// The highest management version `protocols/` knows.
const MANAGEMENT_MAX: u32 = 22;

/// What a change's sender waits on.
type Reply = oneshot::Sender<Result<(), PlasmaError>>;

/// A change on its way to the thread.
struct Command {
    output: String,
    change: OutputChange,
    reply: Reply,
}

/// Plasma's screens, read and changed over Wayland on the thread
/// `plasma-wayland`.
pub struct WaylandPlasma {
    screens: Screens,
    commands: mpsc::UnboundedSender<Command>,
    /// Wakes the thread when a command is sent.
    wake: Arc<OwnedFd>,
}

impl WaylandPlasma {
    /// Connects, binds the device registry and waits for every screen's
    /// first `done`, so the first list is complete. The connecting happens
    /// on the thread `plasma-wayland`: a compositor that never answers
    /// leaves only that thread waiting, so the caller can still give up
    /// (on a stop signal, say) by dropping the future.
    pub async fn connect() -> Result<WaylandPlasma, PlasmaError> {
        let wake = Arc::new(
            rustix::event::eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)
                .map_err(|err| PlasmaError::Thread(err.to_string()))?,
        );
        let thread_wake = Arc::clone(&wake);
        let (commands, commands_rx) = mpsc::unbounded_channel();
        let (first_tx, first_rx) = oneshot::channel();
        thread::Builder::new()
            .name(String::from("plasma-wayland"))
            .spawn(move || match connect_blocking() {
                Ok((queue, state, rx)) => {
                    // Nobody waits any more: the caller gave up.
                    if first_tx.send(Ok(rx)).is_ok() {
                        run(queue, state, commands_rx, &thread_wake);
                    }
                }
                Err(err) => {
                    let _ = first_tx.send(Err(err));
                }
            })
            .map_err(|err| PlasmaError::Thread(err.to_string()))?;
        let screens = first_rx.await.map_err(|_| PlasmaError::Gone)??;
        Ok(WaylandPlasma { screens, commands, wake })
    }
}

impl Plasma for WaylandPlasma {
    fn screens(&self) -> watch::Receiver<Vec<PlasmaScreen>> {
        self.screens.clone()
    }

    fn apply(&self, output: &str, change: OutputChange) -> oneshot::Receiver<Result<(), PlasmaError>> {
        let (reply, rx) = oneshot::channel();
        let command = Command { output: output.to_owned(), change, reply };
        match self.commands.send(command) {
            Ok(()) => {
                // Can only fail if the counter is full, and then the thread
                // is awake anyway.
                let _ = rustix::io::write(&*self.wake, &1u64.to_ne_bytes());
            }
            // The thread is gone.
            Err(mpsc::error::SendError(command)) => {
                let _ = command.reply.send(Err(PlasmaError::Gone));
            }
        }
        rx
    }
}

type Screens = watch::Receiver<Vec<PlasmaScreen>>;

/// Connects and reads the first list. Blocks.
fn connect_blocking() -> Result<(EventQueue<State>, State, Screens), PlasmaError> {
    let conn = Connection::connect_to_env().map_err(|err| PlasmaError::NoCompositor(err.to_string()))?;
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    let registry = conn.display().get_registry(&qh, ());
    let mut state = State::default();
    queue.roundtrip(&mut state).map_err(lost)?;

    let (name, offered) = state
        .globals
        .iter()
        .flatten()
        .find(|(_, interface, _)| interface == REGISTRY)
        .map(|&(name, _, version)| (name, version))
        .ok_or(PlasmaError::ProtocolMissing(REGISTRY))?;
    if offered < REGISTRY_MIN {
        tracing::error!("the compositor offers {REGISTRY} v{offered}; Kuantum needs v{REGISTRY_MIN} or higher");
        return Err(PlasmaError::ProtocolMissing(REGISTRY));
    }
    let version = offered.min(REGISTRY_MAX);
    let _device_registry: KdeOutputDeviceRegistryV2 = registry.bind(name, version, &qh, ());
    tracing::info!("bound {REGISTRY} v{version} (offered v{offered})");
    // Without it the screens can still be read; every change is refused.
    match state.globals.iter().flatten().find(|(_, interface, _)| interface == MANAGEMENT) {
        Some(&(name, _, offered)) => {
            let version = offered.min(MANAGEMENT_MAX);
            state.management = Some(registry.bind(name, version, &qh, ()));
            tracing::info!("bound {MANAGEMENT} v{version} (offered v{offered})");
        }
        None => tracing::error!("the compositor doesn't offer {MANAGEMENT}; Kuantum can't change Plasma's values"),
    }
    // Only needed to bind; dropped so it doesn't grow with every hotplug.
    state.globals = None;

    // The `output` events, then every device's first batch up to `done`.
    queue.roundtrip(&mut state).map_err(lost)?;
    while !state.devices.iter().all(|device| device.events.committed().is_some()) {
        queue.blocking_dispatch(&mut state).map_err(lost)?;
    }
    let first = state.screens();
    tracing::debug!("Plasma's screens: {first:?}");
    let (tx, rx) = watch::channel(first);
    state.tx = Some(tx);
    Ok((queue, state, rx))
}

/// Logs why the connection failed (a protocol error, say), as
/// [`PlasmaError::Gone`] doesn't carry it.
fn lost(err: DispatchError) -> PlasmaError {
    tracing::error!("Wayland: {err}");
    PlasmaError::Gone
}

/// Dispatches events and changes until the connection goes away or nobody
/// listens. Returning drops the sender, which tells the listeners (see
/// [`super::gone`]); every change not yet applied resolves to
/// [`PlasmaError::Gone`].
fn run(mut queue: EventQueue<State>, mut state: State, mut commands: mpsc::UnboundedReceiver<Command>, wake: &OwnedFd) {
    let qh = queue.handle();
    if let Err(err) = dispatch(&mut queue, &mut state, &mut commands, wake, &qh) {
        tracing::error!("Wayland: {err}");
    }
    commands.close();
    let mut waiters = state.requests.drain();
    waiters.extend(state.in_flight.drain(..).flat_map(|flight| flight.waiters));
    while let Ok(command) = commands.try_recv() {
        waiters.push(command.reply);
    }
    for waiter in waiters {
        let _ = waiter.send(Err(PlasmaError::Gone));
    }
}

/// The loop of [`run`]: waits on the connection and on `wake` at once.
fn dispatch(
    queue: &mut EventQueue<State>,
    state: &mut State,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    wake: &OwnedFd,
    qh: &QueueHandle<State>,
) -> Result<(), String> {
    loop {
        while let Ok(Command { output, change, reply }) = commands.try_recv() {
            state.requests.push(&output, change, reply);
            state.start(&output, qh);
        }
        queue.dispatch_pending(state).map_err(|err| err.to_string())?;
        if state.tx.as_ref().is_some_and(|tx| tx.is_closed()) {
            return Ok(());
        }
        match queue.flush() {
            Err(WaylandError::Io(err)) if err.kind() == std::io::ErrorKind::WouldBlock => {}
            result => result.map_err(|err| err.to_string())?,
        }
        // `None`: events already queued, dispatch them first.
        let Some(guard) = queue.prepare_read() else { continue };
        let (wayland_ready, woken) = {
            let connection = guard.connection_fd();
            let mut fds = [PollFd::new(&connection, PollFlags::IN), PollFd::new(wake, PollFlags::IN)];
            match rustix::event::poll(&mut fds, None) {
                Ok(_) => {}
                Err(rustix::io::Errno::INTR) => continue,
                Err(err) => return Err(format!("poll: {err}")),
            }
            (!fds[0].revents().is_empty(), !fds[1].revents().is_empty())
        };
        if wayland_ready {
            match guard.read() {
                Ok(_) => {}
                Err(WaylandError::Io(err)) if err.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(err) => return Err(err.to_string()),
            }
        } else {
            drop(guard);
        }
        if woken {
            // Resets the counter; the commands are taken at the top.
            let _ = rustix::io::read(wake, &mut [0u8; 8]);
        }
    }
}

/// One device and its events: a change counts only once its `done`
/// arrives, so a burst is never published half-way.
struct Device {
    proxy: KdeOutputDeviceV2,
    events: DeviceBatch,
    /// Its modes, released with it.
    modes: Vec<KdeOutputDeviceModeV2>,
}

/// One change Plasma is applying.
struct InFlight {
    output: String,
    config: KdeOutputConfigurationV2,
    waiters: Vec<Reply>,
    /// From `failure_reason`, before `failed`.
    reason: Option<String>,
}

struct State {
    /// The globals, until the registry is bound.
    globals: Option<Vec<(u32, String, u32)>>,
    devices: Vec<Device>,
    /// Set once the first list is complete.
    tx: Option<watch::Sender<Vec<PlasmaScreen>>>,
    management: Option<KdeOutputManagementV2>,
    /// Changes waiting for their output's change in flight.
    requests: Queue<Reply>,
    /// At most one per output.
    in_flight: Vec<InFlight>,
}

impl Default for State {
    fn default() -> Self {
        State {
            globals: Some(Vec::new()),
            devices: Vec::new(),
            tx: None,
            management: None,
            requests: Queue::default(),
            in_flight: Vec::new(),
        }
    }
}

impl State {
    /// Sends the output's next change, unless one is in flight. A change
    /// refused before reaching Plasma resolves at once, and the next one
    /// is tried.
    fn start(&mut self, output: &str, qh: &QueueHandle<State>) {
        if self.in_flight.iter().any(|flight| flight.output == output) {
            return;
        }
        while let Some((change, waiters)) = self.requests.pop(output) {
            match self.send(output, change, qh) {
                Ok(config) => {
                    tracing::debug!("applying {change:?} to {output}");
                    self.in_flight.push(InFlight { output: output.to_owned(), config, waiters, reason: None });
                    return;
                }
                Err(err) => {
                    tracing::warn!("{change:?} for {output}: {err}");
                    for waiter in waiters {
                        let _ = waiter.send(Err(err.clone()));
                    }
                }
            }
        }
    }

    /// Checks a change and sends it as one configuration.
    fn send(
        &self,
        output: &str,
        change: OutputChange,
        qh: &QueueHandle<State>,
    ) -> Result<KdeOutputConfigurationV2, PlasmaError> {
        let change = check_change(&self.screens(), output, change)?;
        let management = self.management.as_ref().ok_or(PlasmaError::ProtocolMissing(MANAGEMENT))?;
        if management.version() < change.since() {
            return Err(PlasmaError::Refused(format!(
                "Plasma's {MANAGEMENT} v{} is too old; this change needs v{}",
                management.version(),
                change.since()
            )));
        }
        let device = self
            .devices
            .iter()
            .find(|device| device.events.committed().and_then(|ev| ev.name.as_deref()) == Some(output))
            .ok_or_else(|| PlasmaError::Refused(format!("no screen {output}")))?;
        let dev = &device.proxy;
        let config = management.create_configuration(qh, ());
        match change {
            OutputChange::Brightness(percent) => config.set_brightness(dev, brightness_to_protocol(percent)),
            OutputChange::SdrBrightness(nits) => config.set_sdr_brightness(dev, nits),
            OutputChange::PeakOverride(nits) => {
                let current = device.events.committed().and_then(|ev| ev.brightness_overrides);
                let (peak, average, min) = peak_overrides(nits, current);
                config.set_brightness_overrides(dev, peak, average, min);
            }
            OutputChange::Hdr(on) => config.set_high_dynamic_range(dev, u32::from(on)),
            OutputChange::DdcCiAllowed(allowed) => config.set_ddc_ci_allowed(dev, u32::from(allowed)),
        }
        config.apply();
        Ok(config)
    }

    /// Plasma answered a configuration: resolves its waiters and starts
    /// the output's next change.
    fn finished(&mut self, config: &KdeOutputConfigurationV2, result: Result<(), ()>, qh: &QueueHandle<State>) {
        let Some(index) = self.in_flight.iter().position(|flight| &flight.config == config) else { return };
        let flight = self.in_flight.remove(index);
        flight.config.destroy();
        let result = result.map_err(|()| {
            let reason = flight.reason.unwrap_or_else(|| String::from("no reason given"));
            tracing::warn!("Plasma refused a change to {}: {reason}", flight.output);
            PlasmaError::Refused(reason)
        });
        for waiter in flight.waiters {
            let _ = waiter.send(result.clone());
        }
        self.start(&flight.output, qh);
    }

    fn screens(&self) -> Vec<PlasmaScreen> {
        screens_from_devices(self.devices.iter().filter_map(|device| device.events.committed()))
    }

    /// Sends the list when it changed.
    fn publish(&self) {
        let Some(tx) = &self.tx else { return };
        let screens = self.screens();
        tx.send_if_modified(|current| {
            if *current == screens {
                return false;
            }
            tracing::debug!("Plasma's screens changed: {screens:?}");
            *current = screens;
            true
        });
    }
}

impl Dispatch<WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        _: &WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global { name, interface, version } = event
            && let Some(globals) = &mut state.globals
        {
            globals.push((name, interface, version));
        }
    }
}

impl Dispatch<KdeOutputDeviceRegistryV2, ()> for State {
    fn event(
        state: &mut Self,
        _: &KdeOutputDeviceRegistryV2,
        event: kde_output_device_registry_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            kde_output_device_registry_v2::Event::Output { output } => {
                state.devices.push(Device { proxy: output, events: DeviceBatch::default(), modes: Vec::new() });
            }
            kde_output_device_registry_v2::Event::Finished => {
                tracing::warn!("Plasma stopped announcing new screens");
            }
        }
    }

    event_created_child!(State, KdeOutputDeviceRegistryV2, [
        kde_output_device_registry_v2::EVT_OUTPUT_OPCODE => (KdeOutputDeviceV2, ()),
    ]);
}

impl Dispatch<KdeOutputDeviceV2, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &KdeOutputDeviceV2,
        event: kde_output_device_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use kde_output_device_v2::Event;

        let Some(index) = state.devices.iter().position(|device| &device.proxy == proxy) else { return };
        let ev = &mut state.devices[index].events.pending;
        match event {
            Event::Name { name } => ev.name = Some(name),
            Event::Geometry { make, model, .. } => {
                ev.make = Some(make);
                ev.model = Some(model);
            }
            Event::SerialNumber { serialNumber } => ev.serial_number = Some(serialNumber),
            Event::EisaId { eisaId } => ev.eisa_id = Some(eisaId),
            Event::Edid { raw } => ev.edid = Some(raw),
            Event::Uuid { uuid } => ev.uuid = Some(uuid),
            Event::Enabled { enabled } => ev.enabled = Some(enabled),
            Event::Capabilities { flags } => {
                ev.capabilities = Some(match flags {
                    WEnum::Value(flags) => flags.bits(),
                    WEnum::Unknown(bits) => bits,
                })
            }
            Event::HighDynamicRange { hdr_enabled } => ev.high_dynamic_range = Some(hdr_enabled),
            Event::SdrBrightness { sdr_brightness } => ev.sdr_brightness = Some(sdr_brightness),
            Event::BrightnessMetadata { max_peak_brightness, max_frame_average_brightness, min_brightness } => {
                ev.brightness_metadata = Some((max_peak_brightness, max_frame_average_brightness, min_brightness))
            }
            Event::BrightnessOverrides { max_peak_brightness, max_average_brightness, min_brightness } => {
                ev.brightness_overrides = Some((max_peak_brightness, max_average_brightness, min_brightness))
            }
            Event::Brightness { brightness } => ev.brightness = Some(brightness),
            Event::DdcCiAllowed { allowed } => ev.ddc_ci_allowed = Some(allowed),
            Event::Mode { mode } => state.devices[index].modes.push(mode),
            Event::Done => {
                state.devices[index].events.done();
                state.publish();
            }
            Event::Removed => {
                let device = state.devices.remove(index);
                device.modes.iter().for_each(release_mode);
                // Devices exist only since v21, where `release` exists too.
                device.proxy.release();
                state.publish();
            }
            _ => {}
        }
    }

    event_created_child!(State, KdeOutputDeviceV2, [
        kde_output_device_v2::EVT_MODE_OPCODE => (KdeOutputDeviceModeV2, ()),
    ]);
}

impl Dispatch<KdeOutputDeviceModeV2, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &KdeOutputDeviceModeV2,
        event: kde_output_device_mode_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let kde_output_device_mode_v2::Event::Removed = event {
            for device in &mut state.devices {
                device.modes.retain(|mode| mode != proxy);
            }
            release_mode(proxy);
        }
    }
}

impl Dispatch<KdeOutputManagementV2, ()> for State {
    fn event(
        _: &mut Self,
        _: &KdeOutputManagementV2,
        _: kde_output_management_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<KdeOutputConfigurationV2, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &KdeOutputConfigurationV2,
        event: kde_output_configuration_v2::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        use kde_output_configuration_v2::Event;

        match event {
            Event::Applied => state.finished(proxy, Ok(()), qh),
            Event::Failed => state.finished(proxy, Err(()), qh),
            Event::FailureReason { reason } => {
                if let Some(flight) = state.in_flight.iter_mut().find(|flight| &flight.config == proxy) {
                    flight.reason = Some(reason);
                }
            }
        }
    }
}

/// Releases a mode the client no longer uses; `release` exists since v26.
fn release_mode(mode: &KdeOutputDeviceModeV2) {
    if mode.version() >= 26 {
        mode.release();
    }
}
