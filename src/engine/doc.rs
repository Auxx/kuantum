//! The state document (AC-MON-008.3), built from what the engine knows. No
//! I/O: [`build`] is a pure function of a [`View`].

use serde::Serialize;
use serde_json::{Value, json};

use crate::ddc::DdcDisplay;
use crate::levels::{self, Range};
use crate::plasma::{NORMAL_NITS_MIN, PEAK_NITS, PlasmaScreen};
use crate::settings::{ScreenSettings, Settings};

/// What a screen's main slider drives (AC-MON-004.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// DDC/CI brightness of the paired display.
    Ddcci,
    /// A laptop panel's backlight, through Plasma.
    Backlight,
    /// Plasma's software brightness.
    Software,
}

/// One screen, as the document shows it.
pub struct ScreenView<'a> {
    pub plasma: &'a PlasmaScreen,
    pub settings: Option<&'a ScreenSettings>,
    pub kind: Kind,
    /// The paired display; only for a `ddcci` screen.
    pub display: Option<&'a DdcDisplay>,
    /// The main slider's level, as the engine last set or worked it out
    /// (AC-MON-004.4); `None` while unknown.
    pub level: Option<u8>,
    pub detecting: bool,
    pub warning: Option<&'a str>,
}

/// Everything the document shows.
pub struct View<'a> {
    pub settings: &'a Settings,
    pub screens: Vec<ScreenView<'a>>,
    /// Every display detection found, usable or not.
    pub displays: &'a [DdcDisplay],
}

/// The step of the HDR sliders, nits (AC-MON-007.2).
const HDR_STEP: u32 = 10;

/// The state document for `view` (AC-MON-008.3).
pub fn build(view: &View) -> Value {
    let settings = view.settings;
    let mut screens: Vec<&ScreenView> = view.screens.iter().collect();
    screens.sort_by(|a, b| a.plasma.output.cmp(&b.plasma.output));
    let levels: Vec<u8> = screens.iter().filter_map(|s| s.level).collect();
    let mut displays: Vec<&DdcDisplay> = view.displays.iter().filter(|d| d.usable).collect();
    displays.sort_by_key(|d| d.bus);
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "differenceMode": settings.difference_mode.as_str(),
        "ownKeys": settings.own_keys,
        "plasmaDdcCi": view.screens.iter().any(|s| s.plasma.ddc_ci_allowed == Some(true)),
        "allLevel": levels::all_level(&levels, settings.difference_mode),
        "screens": screens.iter().map(|s| screen(s)).collect::<Vec<_>>(),
        "displays": displays.iter().map(|d| display(d)).collect::<Vec<_>>(),
    })
}

fn screen(s: &ScreenView) -> Value {
    let p = s.plasma;
    let default = default_name(p);
    let name = s.settings.and_then(|s| s.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| default.clone());
    let range = s.settings.map_or(Range::DEFAULT, |s| s.range);
    let via_ddc_ci = !p.hdr_on && p.ddc_ci_allowed == Some(true) && s.kind == Kind::Ddcci;
    json!({
        "output": p.output,
        "name": name,
        "defaultName": default,
        "kind": s.kind,
        "detecting": s.detecting,
        "warning": s.warning,
        "level": s.level,
        "range": range.as_array(),
        "display": s.display.filter(|_| s.kind == Kind::Ddcci).map(display),
        "software": p.brightness_percent.map(|percent| json!({ "percent": percent, "viaDdcCi": via_ddc_ci })),
        "hdr": hdr(p),
    })
}

fn hdr(p: &PlasmaScreen) -> Value {
    if !p.hdr_supported {
        return json!({
            "supported": false, "on": null, "peak": null, "normal": null,
            "peakRange": null, "normalRange": null, "step": null,
        });
    }
    let peak = p.peak_override_nits.or(p.peak_nits);
    let normal_max = peak.unwrap_or(*PEAK_NITS.end()).min(*PEAK_NITS.end());
    json!({
        "supported": true,
        "on": p.hdr_on,
        "peak": peak,
        "normal": p.sdr_brightness_nits,
        "peakRange": [PEAK_NITS.start(), PEAK_NITS.end()],
        "normalRange": [NORMAL_NITS_MIN, normal_max],
        "step": HDR_STEP,
    })
}

fn display(d: &DdcDisplay) -> Value {
    json!({ "id": display_id(d.bus), "label": display_label(d) })
}

/// The level a screen's brightness stands for (AC-MON-004.4): the DDC/CI
/// value `(current, max)` on a `ddcci` screen, Plasma's brightness on the
/// others; `None` when that isn't known.
pub fn brightness_level(kind: Kind, ddc_value: Option<(u16, u16)>, plasma: &PlasmaScreen, range: Range) -> Option<u8> {
    match kind {
        Kind::Ddcci => ddc_value.map(|(value, max)| levels::value_to_level(value, range, max)),
        Kind::Backlight | Kind::Software => {
            plasma.brightness_percent.map(|percent| levels::value_to_level(percent.into(), range, 100))
        }
    }
}

/// A screen's default name: manufacturer ID, model and output name,
/// `HKC S2741LM (DP-2)`; the output name alone when Plasma gave no model.
pub fn default_name(p: &PlasmaScreen) -> String {
    match words(&[&p.eisa_id, &p.model]) {
        model if model.is_empty() => p.output.clone(),
        model => format!("{model} ({})", p.output),
    }
}

/// A display's `id` in the document: `i2c-8`.
pub fn display_id(bus: u32) -> String {
    format!("i2c-{bus}")
}

/// A display's label: `DDC/CI on i2c-8 (HKC S2741LM)`.
pub fn display_label(d: &DdcDisplay) -> String {
    match words(&[&d.mfg, &d.model]) {
        model if model.is_empty() => format!("DDC/CI on {}", display_id(d.bus)),
        model => format!("DDC/CI on {} ({model})", display_id(d.bus)),
    }
}

/// The non-empty parts, trimmed, joined with spaces.
fn words(parts: &[&str]) -> String {
    parts.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ddc::DdcBackend;
    use crate::ddc::fake::{FakeDdc, FakeDisplay};
    use crate::levels::DifferenceMode;

    fn display(bus: u32) -> DdcDisplay {
        FakeDdc::new(vec![FakeDisplay::new(bus)]).detect().remove(0)
    }

    fn range(min: u8, max: u8) -> Range {
        Range::new(min, max).unwrap()
    }

    fn view<'a>(
        plasma: &'a PlasmaScreen,
        kind: Kind,
        display: Option<&'a DdcDisplay>,
        level: Option<u8>,
    ) -> ScreenView<'a> {
        ScreenView { plasma, settings: None, kind, display, level, detecting: false, warning: None }
    }

    #[test]
    fn ac_mon_008_3_document_fields() {
        let mut settings = Settings::default();
        let left = ScreenSettings { name: Some(String::from("Left")), range: range(10, 80), pairing: None };
        settings.screens.insert(String::from("DP-2"), left);
        let dp2 = PlasmaScreen { peak_override_nits: Some(600), ..PlasmaScreen::test("DP-2") };
        let displays = [display(8)];
        let left = &settings.screens["DP-2"];
        let level = brightness_level(Kind::Ddcci, Some((45, 100)), &dp2, left.range);
        assert_eq!(level, Some(50));
        let screen = ScreenView { settings: Some(left), ..view(&dp2, Kind::Ddcci, Some(&displays[0]), level) };
        let doc = build(&View { settings: &settings, screens: vec![screen], displays: &displays });
        assert_eq!(
            doc,
            json!({
                "version": env!("CARGO_PKG_VERSION"),
                "differenceMode": "keep-gap",
                "ownKeys": true,
                "plasmaDdcCi": true,
                "allLevel": 50,
                "screens": [{
                    "output": "DP-2",
                    "name": "Left",
                    "defaultName": "HKC S2741LM (DP-2)",
                    "kind": "ddcci",
                    "detecting": false,
                    "warning": null,
                    "level": 50,
                    "range": [10, 80],
                    "display": { "id": "i2c-8", "label": "DDC/CI on i2c-8 (HKC S2741LM)" },
                    "software": { "percent": 100, "viaDdcCi": false },
                    "hdr": {
                        "supported": true, "on": true, "peak": 600, "normal": 203,
                        "peakRange": [100, 2000], "normalRange": [50, 600], "step": 10
                    }
                }],
                "displays": [{ "id": "i2c-8", "label": "DDC/CI on i2c-8 (HKC S2741LM)" }],
            })
        );
    }

    #[test]
    fn ac_mon_005_5_all_level_in_document() {
        let (dp2, dp3) = (PlasmaScreen::test("DP-2"), PlasmaScreen::test("DP-3"));
        let mut settings = Settings::default();
        let screens = || vec![view(&dp2, Kind::Software, None, Some(30)), view(&dp3, Kind::Software, None, Some(60))];
        let doc = build(&View { settings: &settings, screens: screens(), displays: &[] });
        assert_eq!(doc["allLevel"], 45);
        settings.difference_mode = DifferenceMode::MatchDimmest;
        let doc = build(&View { settings: &settings, screens: screens(), displays: &[] });
        assert_eq!(doc["allLevel"], 30);
        assert_eq!(doc["differenceMode"], "match-dimmest");
    }

    #[test]
    fn all_level_skips_unknown_levels() {
        let (dp2, dp3) = (PlasmaScreen::test("DP-2"), PlasmaScreen::test("DP-3"));
        let settings = Settings::default();
        let screens = vec![view(&dp2, Kind::Software, None, None), view(&dp3, Kind::Software, None, Some(60))];
        assert_eq!(build(&View { settings: &settings, screens, displays: &[] })["allLevel"], 60);
        let screens = vec![view(&dp2, Kind::Software, None, None)];
        assert_eq!(build(&View { settings: &settings, screens, displays: &[] })["allLevel"], Value::Null);
    }

    #[test]
    fn screens_sorted_by_output() {
        let (dp2, dp3) = (PlasmaScreen::test("DP-2"), PlasmaScreen::test("DP-3"));
        let settings = Settings::default();
        let screens = vec![view(&dp3, Kind::Software, None, None), view(&dp2, Kind::Software, None, None)];
        let doc = build(&View { settings: &settings, screens, displays: &[] });
        assert_eq!(doc["screens"][0]["output"], "DP-2");
        assert_eq!(doc["screens"][1]["output"], "DP-3");
    }

    #[test]
    fn displays_usable_sorted_by_bus() {
        let settings = Settings::default();
        let unusable = DdcDisplay { usable: false, ..display(7) };
        let displays = [display(9), unusable, display(8)];
        let doc = build(&View { settings: &settings, screens: vec![], displays: &displays });
        assert_eq!(
            doc["displays"].as_array().unwrap().iter().map(|d| &d["id"]).collect::<Vec<_>>(),
            ["i2c-8", "i2c-9"]
        );
    }

    #[test]
    fn default_name_is_model_and_output() {
        assert_eq!(default_name(&PlasmaScreen::test("DP-2")), "HKC S2741LM (DP-2)");
        let bare = PlasmaScreen { eisa_id: String::new(), model: String::new(), ..PlasmaScreen::test("eDP-1") };
        assert_eq!(default_name(&bare), "eDP-1");
        let model_only = PlasmaScreen { eisa_id: String::new(), ..PlasmaScreen::test("DP-3") };
        assert_eq!(default_name(&model_only), "S2741LM (DP-3)");
    }

    #[test]
    fn display_label_format() {
        assert_eq!(display_label(&display(8)), "DDC/CI on i2c-8 (HKC S2741LM)");
        let bare = DdcDisplay { mfg: String::new(), model: String::new(), ..display(9) };
        assert_eq!(display_label(&bare), "DDC/CI on i2c-9");
    }

    #[test]
    fn empty_user_name_gives_default() {
        let mut settings = Settings::default();
        let blank = ScreenSettings { name: Some(String::new()), ..ScreenSettings::default() };
        settings.screens.insert(String::from("DP-2"), blank);
        let dp2 = PlasmaScreen::test("DP-2");
        let screen = ScreenView { settings: Some(&settings.screens["DP-2"]), ..view(&dp2, Kind::Software, None, None) };
        let doc = build(&View { settings: &settings, screens: vec![screen], displays: &[] });
        assert_eq!(doc["screens"][0]["name"], "HKC S2741LM (DP-2)");
    }

    #[test]
    fn software_level_from_plasma() {
        let dp2 = PlasmaScreen { brightness_percent: Some(50), ..PlasmaScreen::test("DP-2") };
        assert_eq!(brightness_level(Kind::Software, None, &dp2, Range::DEFAULT), Some(50));
        assert_eq!(brightness_level(Kind::Backlight, None, &dp2, range(10, 80)), Some(57));
        assert_eq!(brightness_level(Kind::Ddcci, Some((200, 200)), &dp2, Range::DEFAULT), Some(100));
    }

    #[test]
    fn unknown_level_is_null() {
        let dp2 = PlasmaScreen { brightness_percent: None, ..PlasmaScreen::test("DP-2") };
        assert_eq!(brightness_level(Kind::Software, None, &dp2, Range::DEFAULT), None);
        assert_eq!(brightness_level(Kind::Ddcci, None, &PlasmaScreen::test("DP-2"), Range::DEFAULT), None);
        let settings = Settings::default();
        let doc =
            build(&View { settings: &settings, screens: vec![view(&dp2, Kind::Software, None, None)], displays: &[] });
        assert_eq!(doc["screens"][0]["level"], Value::Null);
        assert_eq!(doc["screens"][0]["software"], Value::Null);
        assert_eq!(doc["allLevel"], Value::Null);
    }

    #[test]
    fn hdr_absent_when_unsupported() {
        let dp2 = PlasmaScreen { hdr_supported: false, hdr_on: false, ..PlasmaScreen::test("DP-2") };
        let settings = Settings::default();
        let doc =
            build(&View { settings: &settings, screens: vec![view(&dp2, Kind::Software, None, None)], displays: &[] });
        assert_eq!(
            doc["screens"][0]["hdr"],
            json!({
                "supported": false, "on": null, "peak": null, "normal": null,
                "peakRange": null, "normalRange": null, "step": null
            })
        );
    }

    #[test]
    fn hdr_peak_falls_back_to_reported() {
        let dp2 = PlasmaScreen { peak_override_nits: None, peak_nits: Some(4000), ..PlasmaScreen::test("DP-2") };
        let settings = Settings::default();
        let doc =
            build(&View { settings: &settings, screens: vec![view(&dp2, Kind::Software, None, None)], displays: &[] });
        assert_eq!(doc["screens"][0]["hdr"]["peak"], 4000);
        assert_eq!(doc["screens"][0]["hdr"]["normalRange"], json!([50, 2000]));
    }

    #[test]
    fn via_ddc_ci_only_for_sdr_ddcci() {
        let settings = Settings::default();
        let displays = [display(8)];
        let via = |plasma: &PlasmaScreen, kind, display| {
            let doc = build(&View {
                settings: &settings,
                screens: vec![view(plasma, kind, display, None)],
                displays: &displays,
            });
            doc["screens"][0]["software"]["viaDdcCi"].clone()
        };
        let sdr = PlasmaScreen { hdr_on: false, ..PlasmaScreen::test("DP-2") };
        assert_eq!(via(&sdr, Kind::Ddcci, Some(&displays[0])), true);
        assert_eq!(via(&sdr, Kind::Software, None), false);
        assert_eq!(via(&PlasmaScreen::test("DP-2"), Kind::Ddcci, Some(&displays[0])), false, "HDR on");
        let off = PlasmaScreen { ddc_ci_allowed: Some(false), ..sdr.clone() };
        assert_eq!(via(&off, Kind::Ddcci, Some(&displays[0])), false);
    }

    #[test]
    fn plasma_ddc_ci_any() {
        let settings = Settings::default();
        let on = PlasmaScreen::test("DP-2");
        let off = PlasmaScreen { ddc_ci_allowed: Some(false), ..PlasmaScreen::test("DP-3") };
        let none = PlasmaScreen { ddc_ci_allowed: None, ..PlasmaScreen::test("eDP-1") };
        let doc = |screens: Vec<&PlasmaScreen>| {
            let screens = screens.into_iter().map(|p| view(p, Kind::Software, None, None)).collect();
            build(&View { settings: &settings, screens, displays: &[] })["plasmaDdcCi"].clone()
        };
        assert_eq!(doc(vec![&off, &on]), true);
        assert_eq!(doc(vec![&off, &none]), false);
        assert_eq!(doc(vec![]), false);
    }
}
