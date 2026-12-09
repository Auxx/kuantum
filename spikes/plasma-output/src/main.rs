//! Throwaway spike for plan 01: read (and later change) every per-screen
//! value Kuantum needs through Plasma's output protocols.
//!
//! `plasma-output-spike list` prints every `kde_output_device_v2` event.
//! `plasma-output-spike set <output> <what> <value> [--hold SECS] [--ddc-bus N]`
//! changes one value, holds it, then restores the old value the same way.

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
use std::time::{Duration, Instant};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, event_created_child,
    protocol::wl_registry::{self, WlRegistry},
};

const MAX_REGISTRY: u32 = 26;
const MAX_MANAGEMENT: u32 = 22;

/// The values Kuantum changes, as last reported.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Values {
    hdr: u32,
    sdr_brightness: u32,
    brightness: u32,
    /// (peak, average, min) overrides; -1 means none.
    overrides: (i32, i32, i32),
    ddc_ci_allowed: u32,
}

struct Output {
    device: KdeOutputDeviceV2,
    values: Values,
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
    last_done: Option<Instant>,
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
                values: Values::default(),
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
        if state.output_mut(device).is_none() {
            return;
        }
        let text = match &event {
            kde_output_device_v2::Event::Edid { raw } if std::env::var_os("SPIKE_FULL_EDID").is_some() => format!("Edid {{ raw: {raw} }}"),
            kde_output_device_v2::Event::Edid { raw } => {
                format!("Edid {{ raw: <base64, {} chars> {}… }}", raw.len(), &raw[..raw.len().min(32)])
            }
            other => format!("{other:?}"),
        };
        let output = state.output_mut(device).unwrap();
        match event {
            kde_output_device_v2::Event::Name { name } => output.name = name,
            kde_output_device_v2::Event::HighDynamicRange { hdr_enabled } => {
                output.values.hdr = hdr_enabled
            }
            kde_output_device_v2::Event::SdrBrightness { sdr_brightness } => {
                output.values.sdr_brightness = sdr_brightness
            }
            kde_output_device_v2::Event::Brightness { brightness } => {
                output.values.brightness = brightness
            }
            kde_output_device_v2::Event::BrightnessOverrides {
                max_peak_brightness,
                max_average_brightness,
                min_brightness,
            } => {
                output.values.overrides =
                    (max_peak_brightness, max_average_brightness, min_brightness)
            }
            kde_output_device_v2::Event::DdcCiAllowed { allowed } => {
                output.values.ddc_ci_allowed = allowed
            }
            kde_output_device_v2::Event::Done => {
                output.done = true;
                output.events.push(text);
                state.last_done = Some(Instant::now());
                return;
            }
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

/// One change Kuantum makes, as a request on a configuration.
#[derive(Clone, Copy, Debug)]
enum Change {
    Brightness(u32),
    SdrBrightness(u32),
    /// (peak, average, min); -1 clears.
    Overrides(i32, i32, i32),
    Hdr(u32),
    DdcCi(u32),
}

impl Change {
    fn parse(what: &str, value: &str, old: Values) -> Change {
        let on_off = |v: &str| match v {
            "on" | "1" => 1,
            "off" | "0" => 0,
            _ => panic!("expected on/off, got {v}"),
        };
        match what {
            "brightness" => Change::Brightness(value.parse().expect("0-10000")),
            "sdr-brightness" => Change::SdrBrightness(value.parse().expect("nits")),
            "peak" => {
                let peak = if value == "clear" { -1 } else { value.parse().expect("nits or clear") };
                Change::Overrides(peak, old.overrides.1, old.overrides.2)
            }
            "hdr" => Change::Hdr(on_off(value)),
            "ddc-ci" => Change::DdcCi(on_off(value)),
            _ => panic!("unknown value {what}; one of brightness, sdr-brightness, peak, hdr, ddc-ci"),
        }
    }

    /// The same kind of change, back to the old value.
    fn restore(self, old: Values) -> Change {
        match self {
            Change::Brightness(_) => Change::Brightness(old.brightness),
            Change::SdrBrightness(_) => Change::SdrBrightness(old.sdr_brightness),
            Change::Overrides(..) => Change::Overrides(old.overrides.0, old.overrides.1, old.overrides.2),
            Change::Hdr(_) => Change::Hdr(old.hdr),
            Change::DdcCi(_) => Change::DdcCi(old.ddc_ci_allowed),
        }
    }
}

const KWIN_CONFIG: &str = ".config/kwinoutputconfig.json";

fn kwin_config() -> String {
    let path = std::path::Path::new(&std::env::var("HOME").unwrap()).join(KWIN_CONFIG);
    std::fs::read_to_string(path).unwrap_or_default()
}

/// Prints a unified diff of KWin's output configuration between two reads.
fn diff_kwin_config(label: &str, before: &str, after: &str) {
    if before == after {
        println!("kwinoutputconfig.json {label}: unchanged");
        return;
    }
    let dir = std::env::temp_dir();
    let (a, b) = (dir.join("spike-kwin-a.json"), dir.join("spike-kwin-b.json"));
    std::fs::write(&a, before).unwrap();
    std::fs::write(&b, after).unwrap();
    let out = std::process::Command::new("diff").arg("-U1").arg(&a).arg(&b).output().unwrap();
    println!("kwinoutputconfig.json {label}: CHANGED\n{}", String::from_utf8_lossy(&out.stdout));
}

fn ddc_brightness(bus: Option<&str>, label: &str) {
    if let Some(bus) = bus {
        let out = std::process::Command::new("ddcutil")
            .args(["-b", bus, "getvcp", "10", "--brief"])
            .output()
            .unwrap();
        println!("ddcutil -b {bus} getvcp 10 ({label}): {}", String::from_utf8_lossy(&out.stdout).trim());
    }
}

/// Sends one change in its own configuration, applies it and waits for
/// `applied` or `failed`. Returns whether it applied.
fn apply(session: &mut Session, index: usize, change: Change) -> bool {
    let qh = session.queue.handle();
    let device = session.state.outputs[index].device.clone();
    session.state.outcome = None;
    session.state.failure_reason = None;
    session.state.last_done = None;
    session.state.outputs[index].events.clear();

    let config: KdeOutputConfigurationV2 = session.management.create_configuration(&qh, ());
    match change {
        Change::Brightness(v) => config.set_brightness(&device, v),
        Change::SdrBrightness(v) => config.set_sdr_brightness(&device, v),
        Change::Overrides(p, a, m) => config.set_brightness_overrides(&device, p, a, m),
        Change::Hdr(v) => config.set_high_dynamic_range(&device, v),
        Change::DdcCi(v) => config.set_ddc_ci_allowed(&device, v),
    }
    let start = Instant::now();
    config.apply();
    while session.state.outcome.is_none() {
        session.queue.blocking_dispatch(&mut session.state).unwrap();
    }
    let elapsed = start.elapsed();
    // Collect the device's update, which may come right after `applied`.
    let wait_until = Instant::now() + Duration::from_millis(500);
    while session.state.last_done.is_none() && Instant::now() < wait_until {
        session.queue.roundtrip(&mut session.state).unwrap();
        std::thread::sleep(Duration::from_millis(20));
    }
    config.destroy();

    let outcome = session.state.outcome.clone().unwrap();
    match &outcome {
        Ok(()) => println!("{change:?}: APPLIED after {elapsed:.1?}"),
        Err(reason) => println!("{change:?}: FAILED after {elapsed:.1?}, reason: {reason:?}"),
    }
    match session.state.last_done {
        Some(t) => println!("  device update (done) after {:.1?}:", t - start),
        None => println!("  no device update within 500 ms of the outcome"),
    }
    for event in &session.state.outputs[index].events {
        println!("    {event}");
    }
    println!("  values now: {:?}", session.state.outputs[index].values);
    outcome.is_ok()
}

fn set(args: &[String]) {
    let (output_name, what, value) = (&args[0], &args[1], &args[2]);
    let mut hold = 3u64;
    let mut ddc_bus = None;
    let mut no_restore = false;
    let mut rest = args[3..].iter();
    while let Some(flag) = rest.next() {
        match flag.as_str() {
            "--hold" => hold = rest.next().unwrap().parse().unwrap(),
            "--ddc-bus" => ddc_bus = rest.next().cloned(),
            // Recovery only: put a value back by hand after a side effect.
            "--no-restore" => no_restore = true,
            other => panic!("unknown flag {other}"),
        }
    }

    let mut session = connect();
    let index = session
        .state
        .outputs
        .iter()
        .position(|o| &o.name == output_name)
        .unwrap_or_else(|| panic!("no output named {output_name}"));
    let old = session.state.outputs[index].values;
    let change = Change::parse(what, value, old);
    println!("{output_name} before: {old:?}");
    ddc_brightness(ddc_bus.as_deref(), "before");
    let config_before = kwin_config();

    let applied = apply(&mut session, index, change);
    std::thread::sleep(Duration::from_secs(1));
    diff_kwin_config("1 s after the change", &config_before, &kwin_config());
    ddc_brightness(ddc_bus.as_deref(), "with the change");
    std::thread::sleep(Duration::from_secs(hold.saturating_sub(1)));

    let restore = change.restore(old);
    if no_restore {
        println!("--no-restore: leaving the change in place");
        return;
    }
    if applied || session.state.outputs[index].values != old {
        println!("restoring:");
        apply(&mut session, index, restore);
    } else {
        println!("nothing to restore");
    }
    std::thread::sleep(Duration::from_secs(1));
    let final_values = session.state.outputs[index].values;
    println!("{output_name} after restore: {final_values:?}");
    if final_values != old {
        println!("WARNING: values differ from before the spike ran");
    }
    diff_kwin_config("after restore vs before", &config_before, &kwin_config());
    ddc_brightness(ddc_bus.as_deref(), "after restore");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("list") | None => list(),
        Some("set") if args.len() >= 4 => set(&args[1..]),
        Some(other) => {
            eprintln!("unknown command {other}; usage: plasma-output-spike list | set <output> <what> <value> [--hold SECS] [--ddc-bus N]");
            std::process::exit(2);
        }
    }
}
