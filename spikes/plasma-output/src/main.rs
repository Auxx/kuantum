//! Throwaway spike for plan 01: read (and later change) every per-screen
//! value Kuantum needs through Plasma's output protocols.
//!
//! `plasma-output-spike list` prints every `kde_output_device_v2` event.

mod protocols;

use protocols::device::{
    kde_output_device_mode_v2::KdeOutputDeviceModeV2,
    kde_output_device_registry_v2::{self, KdeOutputDeviceRegistryV2},
    kde_output_device_v2::{self, KdeOutputDeviceV2},
};
use protocols::management::{
    kde_output_configuration_v2::{self, KdeOutputConfigurationV2},
    kde_output_management_v2::KdeOutputManagementV2,
};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, event_created_child,
    protocol::wl_registry::{self, WlRegistry},
};

const MAX_REGISTRY: u32 = 26;
const MAX_MANAGEMENT: u32 = 22;

struct Output {
    device: KdeOutputDeviceV2,
    /// Every event since the last `done`, formatted.
    events: Vec<String>,
    done: bool,
    name: String,
}

#[derive(Default)]
struct State {
    globals: Vec<(u32, String, u32)>,
    outputs: Vec<Output>,
    /// Outcome of the last configuration: Some(Ok) on applied, Some(Err) on failed.
    outcome: Option<Result<(), String>>,
    failure_reason: Option<String>,
}

impl State {
    fn output_mut(&mut self, device: &KdeOutputDeviceV2) -> Option<&mut Output> {
        self.outputs.iter_mut().find(|o| &o.device == device)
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
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            state.globals.push((name, interface, version));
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
        if let kde_output_device_registry_v2::Event::Output { output } = event {
            state.outputs.push(Output {
                device: output,
                events: Vec::new(),
                done: false,
                name: String::new(),
            });
        }
    }

    event_created_child!(State, KdeOutputDeviceRegistryV2, [
        kde_output_device_registry_v2::EVT_OUTPUT_OPCODE => (KdeOutputDeviceV2, ()),
    ]);
}

impl Dispatch<KdeOutputDeviceV2, ()> for State {
    fn event(
        state: &mut Self,
        device: &KdeOutputDeviceV2,
        event: kde_output_device_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(output) = state.output_mut(device) else {
            return;
        };
        let text = match &event {
            kde_output_device_v2::Event::Edid { raw } if std::env::var_os("SPIKE_FULL_EDID").is_some() => format!("Edid {{ raw: {raw} }}"),
            kde_output_device_v2::Event::Edid { raw } => {
                format!("Edid {{ raw: <base64, {} chars> {}… }}", raw.len(), &raw[..raw.len().min(32)])
            }
            other => format!("{other:?}"),
        };
        match event {
            kde_output_device_v2::Event::Name { name } => output.name = name,
            kde_output_device_v2::Event::Done => output.done = true,
            _ => {}
        }
        output.events.push(text);
    }

    event_created_child!(State, KdeOutputDeviceV2, [
        kde_output_device_v2::EVT_MODE_OPCODE => (KdeOutputDeviceModeV2, ()),
    ]);
}

impl Dispatch<KdeOutputDeviceModeV2, ()> for State {
    fn event(
        _: &mut Self,
        _: &KdeOutputDeviceModeV2,
        _: protocols::device::kde_output_device_mode_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<KdeOutputManagementV2, ()> for State {
    fn event(
        _: &mut Self,
        _: &KdeOutputManagementV2,
        _: protocols::management::kde_output_management_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<KdeOutputConfigurationV2, ()> for State {
    fn event(
        state: &mut Self,
        _: &KdeOutputConfigurationV2,
        event: kde_output_configuration_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            kde_output_configuration_v2::Event::Applied => state.outcome = Some(Ok(())),
            kde_output_configuration_v2::Event::Failed => {
                state.outcome = Some(Err(state.failure_reason.clone().unwrap_or_default()))
            }
            kde_output_configuration_v2::Event::FailureReason { reason } => {
                state.failure_reason = Some(reason)
            }
            _ => {}
        }
    }
}

struct Session {
    queue: EventQueue<State>,
    state: State,
    management: KdeOutputManagementV2,
}

/// Connects, binds both globals at the highest version offered (capped at
/// what the XML knows) and waits until every output has sent `done`.
fn connect() -> Session {
    let conn = Connection::connect_to_env().expect("no Wayland connection");
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    let registry = conn.display().get_registry(&qh, ());
    let mut state = State::default();
    queue.roundtrip(&mut state).unwrap();

    let find = |iface: &str| {
        state
            .globals
            .iter()
            .find(|(_, i, _)| i == iface)
            .map(|(n, _, v)| (*n, *v))
            .unwrap_or_else(|| panic!("global {iface} not offered"))
    };
    let (reg_name, reg_offered) = find("kde_output_device_registry_v2");
    let (mgmt_name, mgmt_offered) = find("kde_output_management_v2");
    let reg_version = reg_offered.min(MAX_REGISTRY);
    let mgmt_version = mgmt_offered.min(MAX_MANAGEMENT);
    println!(
        "bound kde_output_device_registry_v2 v{reg_version} (offered v{reg_offered}), \
         kde_output_management_v2 v{mgmt_version} (offered v{mgmt_offered})"
    );
    let _device_registry: KdeOutputDeviceRegistryV2 =
        registry.bind(reg_name, reg_version, &qh, ());
    let management: KdeOutputManagementV2 = registry.bind(mgmt_name, mgmt_version, &qh, ());

    queue.roundtrip(&mut state).unwrap();
    while !state.outputs.iter().all(|o| o.done) {
        queue.blocking_dispatch(&mut state).unwrap();
    }
    Session {
        queue,
        state,
        management,
    }
}

fn list() {
    let session = connect();
    for output in &session.state.outputs {
        println!(
            "\n== {} (kde_output_device_v2 v{}, {} events) ==",
            output.name,
            output.device.version(),
            output.events.len()
        );
        for event in &output.events {
            // Modes are many and not what Kuantum needs; keep them short.
            if event.starts_with("Mode {") {
                continue;
            }
            println!("  {event}");
        }
        let modes = output.events.iter().filter(|e| e.starts_with("Mode {")).count();
        println!("  ({modes} Mode events omitted)");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("list") | None => list(),
        Some(other) => {
            eprintln!("unknown command {other}; usage: plasma-output-spike list");
            std::process::exit(2);
        }
    }
}
