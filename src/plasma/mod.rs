//! Plasma's screens, as `kde_output_device_v2` reports them (REQ-MON-001,
//! D-3.1). This module holds the types and the pure conversion from a
//! device's events to a [`PlasmaScreen`]; [`wayland`] collects the events,
//! [`fake`] stands in for Plasma in tests.

pub mod fake;
pub mod queue;
pub mod wayland;

use base64::Engine as _;
use serde::Serialize;
use tokio::sync::{oneshot, watch};

use crate::edid;

/// `capabilities` flag: the screen supports HDR (since v3).
const CAP_HDR: u32 = 0x8;
/// `capabilities` flag: Plasma offers brightness for the screen (since v9).
const CAP_BRIGHTNESS: u32 = 0x80;
/// The protocol's `brightness` for full brightness.
const BRIGHTNESS_MAX: u32 = 10_000;
/// HDR peak brightness Kuantum accepts, nits: the HDR Calibration tool's
/// range (AC-MON-007.2).
pub const PEAK_NITS: std::ops::RangeInclusive<u32> = 100..=2000;
/// The lowest HDR normal brightness Kuantum accepts, nits; the highest is
/// the screen's peak (AC-MON-007.2).
pub const NORMAL_NITS_MIN: u32 = 50;
/// Output-name prefixes of built-in panels (REQ-MON-001).
const PANEL_PREFIXES: [&str; 3] = ["eDP", "LVDS", "DSI"];

/// One screen: an enabled output, with every value Kuantum reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlasmaScreen {
    pub output: String,
    pub uuid: String,
    pub make: String,
    /// The EDID's three-letter manufacturer ID (`HKC`), as libddcutil
    /// reports it too.
    pub eisa_id: String,
    pub model: String,
    pub serial: String,
    pub edid_hash: String,
    pub is_panel: bool,
    /// Software brightness (the backlight on a panel), whole percent;
    /// `None` without the brightness capability.
    pub brightness_percent: Option<u8>,
    pub hdr_supported: bool,
    pub hdr_on: bool,
    /// HDR normal brightness, nits.
    pub sdr_brightness_nits: Option<u32>,
    /// The peak the screen reports, nits.
    pub peak_nits: Option<u32>,
    /// HDR peak brightness as overridden, nits; `None` without an override.
    pub peak_override_nits: Option<u32>,
    /// Plasma's DDC/CI switch.
    pub ddc_ci_allowed: Option<bool>,
}

impl PlasmaScreen {
    /// The screen as it is once Plasma has applied `change`, checked by
    /// [`check_change`].
    pub fn apply(&mut self, change: OutputChange) {
        match change {
            OutputChange::Brightness(percent) => self.brightness_percent = Some(percent),
            OutputChange::SdrBrightness(nits) => self.sdr_brightness_nits = Some(nits),
            OutputChange::PeakOverride(nits) => self.peak_override_nits = nits,
            OutputChange::Hdr(on) => self.hdr_on = on,
            OutputChange::DdcCiAllowed(allowed) => self.ddc_ci_allowed = Some(allowed),
        }
    }

    /// An external DDC/CI-capable HDR screen with plausible values, for
    /// tests.
    pub fn test(output: &str) -> PlasmaScreen {
        PlasmaScreen {
            output: output.to_owned(),
            uuid: format!("uuid-{output}"),
            make: String::from("HKC OVERSEAS LIMITED"),
            eisa_id: String::from("HKC"),
            model: String::from("S2741LM"),
            serial: String::from("0000000000001"),
            edid_hash: String::from("356c6cc8137514a5"),
            is_panel: false,
            brightness_percent: Some(100),
            hdr_supported: true,
            hdr_on: true,
            sdr_brightness_nits: Some(203),
            peak_nits: Some(1405),
            peak_override_nits: Some(1405),
            ddc_ci_allowed: Some(true),
        }
    }
}

/// One device's events, as received: `None` for an event not (yet) sent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceEvents {
    pub name: Option<String>,
    /// From `geometry`.
    pub make: Option<String>,
    /// From `geometry`.
    pub model: Option<String>,
    pub serial_number: Option<String>,
    pub eisa_id: Option<String>,
    /// Base64, as sent.
    pub edid: Option<String>,
    pub uuid: Option<String>,
    pub enabled: Option<i32>,
    pub capabilities: Option<u32>,
    pub high_dynamic_range: Option<u32>,
    pub sdr_brightness: Option<u32>,
    /// `brightness_metadata`: max peak, max frame average (nits), min
    /// (0.0001 nits).
    pub brightness_metadata: Option<(u32, u32, u32)>,
    /// `brightness_overrides`: max peak, max average (nits), min
    /// (0.0001 nits); −1 for no override.
    pub brightness_overrides: Option<(i32, i32, i32)>,
    /// 0–10000.
    pub brightness: Option<u32>,
    pub ddc_ci_allowed: Option<u32>,
}

/// The screen a device's events describe; `None` when the output is
/// disabled or hasn't sent its name.
pub fn screen_from_events(ev: &DeviceEvents) -> Option<PlasmaScreen> {
    if ev.enabled != Some(1) {
        return None;
    }
    let output = ev.name.clone()?;
    let caps = ev.capabilities.unwrap_or(0);
    let hdr_supported = caps & CAP_HDR != 0;
    let text = |field: &Option<String>| field.clone().unwrap_or_default();
    // A malformed EDID is treated like none: pairing then can't use it.
    let edid_bytes = ev
        .edid
        .as_deref()
        .and_then(|b64| base64::engine::general_purpose::STANDARD.decode(b64).ok())
        .unwrap_or_default();
    Some(PlasmaScreen {
        is_panel: PANEL_PREFIXES.iter().any(|prefix| output.starts_with(prefix)),
        output,
        uuid: text(&ev.uuid),
        make: text(&ev.make),
        eisa_id: text(&ev.eisa_id),
        model: text(&ev.model),
        serial: text(&ev.serial_number),
        edid_hash: edid::hash(&edid_bytes),
        brightness_percent: ev
            .brightness
            .filter(|_| caps & CAP_BRIGHTNESS != 0)
            .map(|v| ((v.min(BRIGHTNESS_MAX) + 50) / 100) as u8),
        hdr_supported,
        hdr_on: hdr_supported && ev.high_dynamic_range == Some(1),
        sdr_brightness_nits: ev.sdr_brightness,
        peak_nits: ev.brightness_metadata.map(|(peak, _, _)| peak).filter(|&peak| peak > 0),
        peak_override_nits: ev
            .brightness_overrides
            .and_then(|(peak, _, _)| u32::try_from(peak).ok())
            .filter(|&peak| peak > 0),
        ddc_ci_allowed: ev.ddc_ci_allowed.map(|allowed| allowed != 0),
    })
}

/// One device's events: those since its last `done`, and those up to it.
#[derive(Debug, Clone, Default)]
pub struct DeviceBatch {
    /// Every event so far, the ones since the last `done` included.
    pub pending: DeviceEvents,
    committed: Option<DeviceEvents>,
}

impl DeviceBatch {
    /// The device sent `done`: what it sent so far counts.
    pub fn done(&mut self) {
        self.committed = Some(self.pending.clone());
    }

    /// The events up to the last `done`; `None` before the first.
    pub fn committed(&self) -> Option<&DeviceEvents> {
        self.committed.as_ref()
    }
}

/// The screens of every device, sorted by output name.
pub fn screens_from_devices<'a>(devices: impl IntoIterator<Item = &'a DeviceEvents>) -> Vec<PlasmaScreen> {
    let mut screens: Vec<_> = devices.into_iter().filter_map(screen_from_events).collect();
    screens.sort_by(|a, b| a.output.cmp(&b.output));
    screens
}

/// One change to one screen's values in Plasma (REQ-MON-007).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputChange {
    /// Software brightness (the backlight on a panel), percent 0–100.
    Brightness(u8),
    /// HDR normal brightness, nits.
    SdrBrightness(u32),
    /// HDR peak brightness, nits; `None` clears the override.
    PeakOverride(Option<u32>),
    Hdr(bool),
    /// Plasma's DDC/CI switch.
    DdcCiAllowed(bool),
}

impl OutputChange {
    /// The `kde_output_management_v2` version that has the request.
    pub fn since(self) -> u32 {
        match self {
            OutputChange::Brightness(_) => 9,
            OutputChange::SdrBrightness(_) | OutputChange::Hdr(_) => 4,
            OutputChange::PeakOverride(_) => 7,
            OutputChange::DdcCiAllowed(_) => 14,
        }
    }

    /// A change from `kuantum --apply`'s words: `brightness`, `sdr`, `peak`
    /// (`none` clears), `hdr` or `ddc-ci`, and its value.
    pub fn parse(what: &str, value: &str) -> Result<OutputChange, String> {
        fn parsed<T: std::str::FromStr>(what: &str, value: &str, takes: &str) -> Result<T, String> {
            value.parse().map_err(|_| format!("{what} takes {takes}, not \"{value}\""))
        }
        match what {
            "brightness" => Ok(OutputChange::Brightness(parsed(what, value, "a percent 0–100")?)),
            "sdr" => Ok(OutputChange::SdrBrightness(parsed(what, value, "nits")?)),
            "peak" if value == "none" => Ok(OutputChange::PeakOverride(None)),
            "peak" => Ok(OutputChange::PeakOverride(Some(parsed(what, value, "nits or none")?))),
            "hdr" => Ok(OutputChange::Hdr(parsed(what, value, "true or false")?)),
            "ddc-ci" => Ok(OutputChange::DdcCiAllowed(parsed(what, value, "true or false")?)),
            _ => Err(format!("unknown value \"{what}\"; one of brightness, sdr, peak, hdr, ddc-ci")),
        }
    }
}

/// `set_brightness_overrides`' arguments for a new peak override (`None`
/// clears it), keeping the device's other overrides (`current`, as its
/// `brightness_overrides` event sent them; −1 for none).
pub fn peak_overrides(peak_nits: Option<u32>, current: Option<(i32, i32, i32)>) -> (i32, i32, i32) {
    let (_, average, min) = current.unwrap_or((-1, -1, -1));
    let peak = peak_nits.and_then(|nits| i32::try_from(nits).ok()).unwrap_or(-1);
    (peak, average, min)
}

/// The protocol's `brightness` for a percent; above 100 counts as 100.
pub fn brightness_to_protocol(percent: u8) -> u32 {
    u32::from(percent.min(100)) * (BRIGHTNESS_MAX / 100)
}

/// Checks a change before it reaches Plasma, as KWin checks nothing
/// (technical checks § 1): the output must be a screen, brightness is
/// clamped to 0–100 and nits must be in their range (AC-MON-007.2). Returns
/// the change to send.
pub fn check_change(screens: &[PlasmaScreen], output: &str, change: OutputChange) -> Result<OutputChange, PlasmaError> {
    let screen = screens
        .iter()
        .find(|screen| screen.output == output)
        .ok_or_else(|| PlasmaError::Refused(format!("no screen {output}")))?;
    match change {
        OutputChange::Brightness(percent) => Ok(OutputChange::Brightness(percent.min(100))),
        OutputChange::PeakOverride(Some(nits)) if !PEAK_NITS.contains(&nits) => Err(PlasmaError::Refused(format!(
            "HDR peak brightness {nits} nits is outside {}–{}",
            PEAK_NITS.start(),
            PEAK_NITS.end()
        ))),
        OutputChange::SdrBrightness(nits) => {
            let range = normal_nits_range(screen);
            if range.contains(&nits) {
                Ok(change)
            } else {
                Err(PlasmaError::Refused(format!(
                    "HDR normal brightness {nits} nits is outside {}–{}",
                    range.start(),
                    range.end()
                )))
            }
        }
        _ => Ok(change),
    }
}

/// The HDR normal brightness a screen accepts, nits: from 50 to its HDR
/// peak brightness (the override, else what it reports), never above 2000
/// (AC-MON-007.2).
pub fn normal_nits_range(screen: &PlasmaScreen) -> std::ops::RangeInclusive<u32> {
    let peak = screen.peak_override_nits.or(screen.peak_nits).unwrap_or(*PEAK_NITS.end());
    NORMAL_NITS_MIN..=peak.clamp(NORMAL_NITS_MIN, *PEAK_NITS.end())
}

/// Why Plasma can't be reached or refused a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlasmaError {
    /// No Wayland compositor to connect to.
    NoCompositor(String),
    /// The compositor doesn't offer a protocol Kuantum needs.
    ProtocolMissing(&'static str),
    /// Plasma refused a change, with its reason.
    Refused(String),
    /// The connection to the compositor is gone.
    Gone,
    /// The thread that reads Plasma's screens couldn't start.
    Thread(String),
}

impl std::fmt::Display for PlasmaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlasmaError::NoCompositor(err) => write!(f, "cannot connect to the Wayland compositor: {err}"),
            PlasmaError::ProtocolMissing(what) => write!(f, "the compositor doesn't offer {what}; is this Plasma?"),
            PlasmaError::Refused(reason) => write!(f, "Plasma refused the change: {reason}"),
            PlasmaError::Gone => write!(f, "lost the connection to the Wayland compositor"),
            PlasmaError::Thread(err) => write!(f, "cannot start the thread that reads Plasma's screens: {err}"),
        }
    }
}

impl std::error::Error for PlasmaError {}

/// Plasma's screens, as the engine sees them.
pub trait Plasma: Send + Sync + 'static {
    /// The screens, sorted by output name; updated on every change.
    fn screens(&self) -> watch::Receiver<Vec<PlasmaScreen>>;

    /// Changes one of a screen's values. The receiver resolves once Plasma
    /// has applied the change (and the screens show it) or refused it;
    /// changes to one output are applied in order.
    fn apply(&self, output: &str, change: OutputChange) -> oneshot::Receiver<Result<(), PlasmaError>>;
}

/// Waits until the screens stop being followed: the connection to Plasma
/// is gone (or the fake dropped).
pub async fn gone(mut screens: watch::Receiver<Vec<PlasmaScreen>>) {
    while screens.changed().await.is_ok() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything `DP-2` sent in the technical check (report § 1), EDID
    /// shortened.
    fn dp2() -> DeviceEvents {
        DeviceEvents {
            name: Some(String::from("DP-2")),
            make: Some(String::from("HKC OVERSEAS LIMITED")),
            model: Some(String::from("S2741LM")),
            serial_number: Some(String::from("0000000000001")),
            eisa_id: Some(String::from("HKC")),
            edid: Some(base64::engine::general_purpose::STANDARD.encode((0..=255u8).collect::<Vec<_>>())),
            uuid: Some(String::from("4bba1192-8382-4d12-b13a-b12feeecf14c")),
            enabled: Some(1),
            capabilities: Some(0x2_A3DA),
            high_dynamic_range: Some(1),
            sdr_brightness: Some(203),
            brightness_metadata: Some((1405, 911, 0)),
            brightness_overrides: Some((1405, -1, -1)),
            brightness: Some(10_000),
            ddc_ci_allowed: Some(1),
        }
    }

    #[test]
    fn normal_range_never_inverted() {
        let dim = PlasmaScreen { peak_override_nits: None, peak_nits: Some(40), ..PlasmaScreen::test("DP-2") };
        assert_eq!(normal_nits_range(&dim), 50..=50);
    }

    #[test]
    fn ac_mon_001_1_all_values_mapped() {
        let screen = screen_from_events(&dp2()).unwrap();
        assert_eq!(
            screen,
            PlasmaScreen {
                output: String::from("DP-2"),
                uuid: String::from("4bba1192-8382-4d12-b13a-b12feeecf14c"),
                make: String::from("HKC OVERSEAS LIMITED"),
                eisa_id: String::from("HKC"),
                model: String::from("S2741LM"),
                serial: String::from("0000000000001"),
                edid_hash: String::from("356c6cc8137514a5"),
                is_panel: false,
                brightness_percent: Some(100),
                hdr_supported: true,
                hdr_on: true,
                sdr_brightness_nits: Some(203),
                peak_nits: Some(1405),
                peak_override_nits: Some(1405),
                ddc_ci_allowed: Some(true),
            }
        );
    }

    #[test]
    fn brightness_unit() {
        let at = |v| screen_from_events(&DeviceEvents { brightness: Some(v), ..dp2() }).unwrap().brightness_percent;
        assert_eq!(at(10_000), Some(100));
        assert_eq!(at(5_000), Some(50));
        assert_eq!(at(0), Some(0));
        assert_eq!(at(3_049), Some(30));
        assert_eq!(at(3_050), Some(31));
        // KWin doesn't check ranges (report § 1).
        assert_eq!(at(20_000), Some(100));
    }

    #[test]
    fn no_brightness_capability_is_none() {
        let ev = DeviceEvents { capabilities: Some(0x2_A3DA & !CAP_BRIGHTNESS), ..dp2() };
        assert_eq!(screen_from_events(&ev).unwrap().brightness_percent, None);
    }

    #[test]
    fn ac_mon_007_3_missing_fields_are_none() {
        let ev = DeviceEvents {
            name: Some(String::from("DP-1")),
            enabled: Some(1),
            capabilities: Some(0),
            ..DeviceEvents::default()
        };
        let screen = screen_from_events(&ev).unwrap();
        assert_eq!(screen.brightness_percent, None);
        assert!(!screen.hdr_supported);
        assert!(!screen.hdr_on);
        assert_eq!(screen.sdr_brightness_nits, None);
        assert_eq!(screen.peak_nits, None);
        assert_eq!(screen.peak_override_nits, None);
        assert_eq!(screen.ddc_ci_allowed, None);
        assert_eq!(screen.edid_hash, "");
        assert_eq!(screen.make, "");
    }

    #[test]
    fn no_override_is_none() {
        let ev = DeviceEvents { brightness_overrides: Some((-1, -1, -1)), ..dp2() };
        assert_eq!(screen_from_events(&ev).unwrap().peak_override_nits, None);
    }

    #[test]
    fn hdr_on_needs_hdr_support() {
        let ev = DeviceEvents { capabilities: Some(CAP_BRIGHTNESS), high_dynamic_range: Some(1), ..dp2() };
        let screen = screen_from_events(&ev).unwrap();
        assert!(!screen.hdr_supported);
        assert!(!screen.hdr_on);
    }

    #[test]
    fn disabled_output_is_not_a_screen() {
        assert_eq!(screen_from_events(&DeviceEvents { enabled: Some(0), ..dp2() }), None);
        assert_eq!(screen_from_events(&DeviceEvents { enabled: None, ..dp2() }), None);
    }

    #[test]
    fn nameless_output_is_not_a_screen() {
        assert_eq!(screen_from_events(&DeviceEvents { name: None, ..dp2() }), None);
    }

    #[test]
    fn ac_mon_001_3_edp_is_panel() {
        for name in ["eDP-1", "LVDS-1", "DSI-1"] {
            let ev = DeviceEvents { name: Some(name.to_owned()), ..dp2() };
            assert!(screen_from_events(&ev).unwrap().is_panel, "{name}");
        }
        assert!(!screen_from_events(&dp2()).unwrap().is_panel);
    }

    #[test]
    fn identical_edids_are_two_screens() {
        let a = screen_from_events(&dp2()).unwrap();
        let b = screen_from_events(&DeviceEvents {
            name: Some(String::from("DP-3")),
            uuid: Some(String::from("12eb714c-a698-477f-9003-3e9cbdc4b375")),
            ..dp2()
        })
        .unwrap();
        assert_eq!(a.edid_hash, b.edid_hash);
        assert_ne!(a.output, b.output);
        assert_ne!(a, b);
    }

    #[test]
    fn screens_are_sorted_and_enabled_only() {
        let named = |name: &str| DeviceEvents { name: Some(name.to_owned()), ..dp2() };
        let devices =
            [named("HDMI-A-1"), named("DP-3"), DeviceEvents { enabled: Some(0), ..named("DP-1") }, named("DP-2")];
        let outputs: Vec<_> = screens_from_devices(&devices).into_iter().map(|s| s.output).collect();
        assert_eq!(outputs, ["DP-2", "DP-3", "HDMI-A-1"]);
    }

    #[test]
    fn events_count_only_after_done() {
        let mut batch = DeviceBatch { pending: dp2(), ..DeviceBatch::default() };
        assert_eq!(batch.committed(), None);
        batch.done();
        batch.pending.high_dynamic_range = Some(0);
        assert_eq!(batch.committed().unwrap().high_dynamic_range, Some(1));
        batch.done();
        assert_eq!(batch.committed().unwrap().high_dynamic_range, Some(0));
    }

    #[test]
    fn errors_read_well() {
        assert_eq!(
            PlasmaError::ProtocolMissing("kde_output_device_registry_v2").to_string(),
            "the compositor doesn't offer kde_output_device_registry_v2; is this Plasma?"
        );
        assert_eq!(
            PlasmaError::Thread(String::from("no memory")).to_string(),
            "cannot start the thread that reads Plasma's screens: no memory"
        );
    }

    #[tokio::test]
    async fn gone_when_plasma_goes() {
        let fake = fake::FakePlasma::new(vec![PlasmaScreen::test("DP-2")]);
        let gone = tokio::spawn(gone(fake.screens()));
        fake.set_screens(Vec::new());
        tokio::task::yield_now().await;
        assert!(!gone.is_finished(), "a change is not the end");
        drop(fake);
        tokio::time::timeout(std::time::Duration::from_secs(1), gone).await.expect("gone in time").unwrap();
    }

    fn refused(reason: &str) -> Result<OutputChange, PlasmaError> {
        Err(PlasmaError::Refused(reason.to_owned()))
    }

    #[test]
    fn check_unknown_output() {
        let screens = [PlasmaScreen::test("DP-2")];
        assert_eq!(check_change(&screens, "HDMI-9", OutputChange::Hdr(true)), refused("no screen HDMI-9"));
    }

    #[test]
    fn check_clamps_brightness() {
        let screens = [PlasmaScreen::test("DP-2")];
        assert_eq!(check_change(&screens, "DP-2", OutputChange::Brightness(150)), Ok(OutputChange::Brightness(100)));
        assert_eq!(check_change(&screens, "DP-2", OutputChange::Brightness(0)), Ok(OutputChange::Brightness(0)));
    }

    #[test]
    fn ac_mon_007_2_peak_range() {
        let screens = [PlasmaScreen::test("DP-2")];
        let peak = |nits| check_change(&screens, "DP-2", OutputChange::PeakOverride(Some(nits)));
        assert_eq!(peak(100), Ok(OutputChange::PeakOverride(Some(100))));
        assert_eq!(peak(2000), Ok(OutputChange::PeakOverride(Some(2000))));
        assert_eq!(peak(99), refused("HDR peak brightness 99 nits is outside 100–2000"));
        assert_eq!(peak(2001), refused("HDR peak brightness 2001 nits is outside 100–2000"));
        assert_eq!(peak(0), refused("HDR peak brightness 0 nits is outside 100–2000"));
        assert_eq!(
            check_change(&screens, "DP-2", OutputChange::PeakOverride(None)),
            Ok(OutputChange::PeakOverride(None))
        );
    }

    #[test]
    fn ac_mon_007_2_normal_range_up_to_peak() {
        let normal = |screen: PlasmaScreen, nits| check_change(&[screen], "DP-2", OutputChange::SdrBrightness(nits));
        let dp2 = PlasmaScreen::test("DP-2");
        assert_eq!(normal(dp2.clone(), 50), Ok(OutputChange::SdrBrightness(50)));
        assert_eq!(normal(dp2.clone(), 49), refused("HDR normal brightness 49 nits is outside 50–1405"));
        // The override first.
        let overridden = PlasmaScreen { peak_override_nits: Some(600), ..dp2.clone() };
        assert_eq!(normal(overridden.clone(), 600), Ok(OutputChange::SdrBrightness(600)));
        assert_eq!(normal(overridden, 601), refused("HDR normal brightness 601 nits is outside 50–600"));
        // Else the reported peak, never above 2000.
        let reported = PlasmaScreen { peak_override_nits: None, peak_nits: Some(4000), ..dp2.clone() };
        assert_eq!(normal(reported.clone(), 2000), Ok(OutputChange::SdrBrightness(2000)));
        assert_eq!(normal(reported, 2001), refused("HDR normal brightness 2001 nits is outside 50–2000"));
        let unknown = PlasmaScreen { peak_override_nits: None, peak_nits: None, ..dp2 };
        assert_eq!(normal(unknown, 2000), Ok(OutputChange::SdrBrightness(2000)));
    }

    #[test]
    fn other_changes_pass() {
        let screens = [PlasmaScreen::test("DP-2")];
        for change in [OutputChange::Hdr(false), OutputChange::DdcCiAllowed(false)] {
            assert_eq!(check_change(&screens, "DP-2", change), Ok(change));
        }
    }

    #[test]
    fn brightness_to_protocol_unit() {
        assert_eq!(brightness_to_protocol(0), 0);
        assert_eq!(brightness_to_protocol(40), 4_000);
        assert_eq!(brightness_to_protocol(100), BRIGHTNESS_MAX);
        assert_eq!(brightness_to_protocol(200), BRIGHTNESS_MAX);
    }

    #[test]
    fn request_versions() {
        assert_eq!(OutputChange::Brightness(1).since(), 9);
        assert_eq!(OutputChange::SdrBrightness(1).since(), 4);
        assert_eq!(OutputChange::PeakOverride(None).since(), 7);
        assert_eq!(OutputChange::Hdr(true).since(), 4);
        assert_eq!(OutputChange::DdcCiAllowed(true).since(), 14);
    }

    #[test]
    fn peak_override_keeps_other_overrides() {
        assert_eq!(peak_overrides(Some(600), Some((1405, 300, 5))), (600, 300, 5));
        assert_eq!(peak_overrides(None, Some((1405, 300, 5))), (-1, 300, 5));
        assert_eq!(peak_overrides(Some(600), None), (600, -1, -1));
    }

    #[test]
    fn parse_changes() {
        let parse = OutputChange::parse;
        assert_eq!(parse("brightness", "50"), Ok(OutputChange::Brightness(50)));
        assert_eq!(parse("sdr", "250"), Ok(OutputChange::SdrBrightness(250)));
        assert_eq!(parse("peak", "600"), Ok(OutputChange::PeakOverride(Some(600))));
        assert_eq!(parse("peak", "none"), Ok(OutputChange::PeakOverride(None)));
        assert_eq!(parse("hdr", "true"), Ok(OutputChange::Hdr(true)));
        assert_eq!(parse("ddc-ci", "false"), Ok(OutputChange::DdcCiAllowed(false)));
        assert_eq!(parse("brightness", "lots"), Err(String::from("brightness takes a percent 0–100, not \"lots\"")));
        assert_eq!(parse("hdr", "1"), Err(String::from("hdr takes true or false, not \"1\"")));
        assert_eq!(
            parse("gamma", "1"),
            Err(String::from("unknown value \"gamma\"; one of brightness, sdr, peak, hdr, ddc-ci"))
        );
    }

    #[test]
    fn bad_edid_hashes_to_empty() {
        let ev = DeviceEvents { edid: Some(String::from("not base64!")), ..dp2() };
        assert_eq!(screen_from_events(&ev).unwrap().edid_hash, "");
    }
}
