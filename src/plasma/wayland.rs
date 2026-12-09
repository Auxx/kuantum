//! Plasma's screens over Wayland: binds `kde_output_device_registry_v2`,
//! collects each `kde_output_device_v2`'s events until `done` and publishes
//! the screens on a watch channel. Only wiring: the conversion lives in
//! [`super`].

use std::thread;

use tokio::sync::{oneshot, watch};
use wayland_client::DispatchError;
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, event_created_child};

use self::protocols::device::kde_output_device_mode_v2::{self, KdeOutputDeviceModeV2};
use self::protocols::device::kde_output_device_registry_v2::{self, KdeOutputDeviceRegistryV2};
use self::protocols::device::kde_output_device_v2::{self, KdeOutputDeviceV2};
use super::{DeviceBatch, OutputChange, Plasma, PlasmaError, PlasmaScreen, screens_from_devices};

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

/// Plasma's screens, read over Wayland on the thread `plasma-wayland`.
pub struct WaylandPlasma {
    screens: Screens,
}

impl WaylandPlasma {
    /// Connects, binds the device registry and waits for every screen's
    /// first `done`, so the first list is complete. The connecting happens
    /// on the thread `plasma-wayland`: a compositor that never answers
    /// leaves only that thread waiting, so the caller can still give up
    /// (on a stop signal, say) by dropping the future.
    pub async fn connect() -> Result<WaylandPlasma, PlasmaError> {
        let (first_tx, first_rx) = oneshot::channel();
        thread::Builder::new()
            .name(String::from("plasma-wayland"))
            .spawn(move || match connect_blocking() {
                Ok((queue, state, rx)) => {
                    // Nobody waits any more: the caller gave up.
                    if first_tx.send(Ok(rx)).is_ok() {
                        run(queue, state);
                    }
                }
                Err(err) => {
                    let _ = first_tx.send(Err(err));
                }
            })
            .map_err(|err| PlasmaError::Thread(err.to_string()))?;
        let screens = first_rx.await.map_err(|_| PlasmaError::Gone)??;
        Ok(WaylandPlasma { screens })
    }
}

impl Plasma for WaylandPlasma {
    fn screens(&self) -> watch::Receiver<Vec<PlasmaScreen>> {
        self.screens.clone()
    }

    fn apply(&self, _output: &str, _change: OutputChange) -> oneshot::Receiver<Result<(), PlasmaError>> {
        // Task 2 sends changes to the Wayland thread.
        let (tx, rx) = oneshot::channel();
        let _ = tx.send(Err(PlasmaError::Refused(String::from("not supported yet"))));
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

/// Dispatches until the connection goes away or nobody listens. Returning
/// drops the sender, which tells the listeners (see [`super::gone`]).
fn run(mut queue: EventQueue<State>, mut state: State) {
    loop {
        if let Err(err) = queue.blocking_dispatch(&mut state) {
            lost(err);
            return;
        }
        if state.tx.as_ref().is_some_and(|tx| tx.is_closed()) {
            return;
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

struct State {
    /// The globals, until the registry is bound.
    globals: Option<Vec<(u32, String, u32)>>,
    devices: Vec<Device>,
    /// Set once the first list is complete.
    tx: Option<watch::Sender<Vec<PlasmaScreen>>>,
}

impl Default for State {
    fn default() -> Self {
        State { globals: Some(Vec::new()), devices: Vec::new(), tx: None }
    }
}

impl State {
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

/// Releases a mode the client no longer uses; `release` exists since v26.
fn release_mode(mode: &KdeOutputDeviceModeV2) {
    if mode.version() >= 26 {
        mode.release();
    }
}
