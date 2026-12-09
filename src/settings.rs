//! Kuantum's settings file, `config.toml`: the difference mode, the KDE
//! Integration settings, Plasma's saved brightness keys, and per screen its
//! name, range and pairing memory (NF-3.3, NF-3.4, REQ-MON-003,
//! REQ-MON-004).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::levels::{DifferenceMode, Range};

/// Everything Kuantum keeps between runs.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub difference_mode: DifferenceMode,
    /// Whether the service owns the brightness keys (KDE Integration).
    pub own_keys: bool,
    /// Plasma's own shortcuts for the brightness keys, kept while the
    /// service owns them: action id → Qt key codes (plan 25).
    pub saved_plasma_keys: Option<BTreeMap<String, Vec<i32>>>,
    /// Per screen, by output name (`DP-2`).
    pub screens: BTreeMap<String, ScreenSettings>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            difference_mode: DifferenceMode::KeepGap,
            own_keys: true,
            saved_plasma_keys: None,
            screens: BTreeMap::new(),
        }
    }
}

/// One screen's settings.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenSettings {
    /// The name the user gave it with Rename.
    pub name: Option<String>,
    pub range: Range,
    pub pairing: Option<PairingMemory>,
}

impl Default for ScreenSettings {
    fn default() -> Self {
        ScreenSettings { name: None, range: Range::DEFAULT, pairing: None }
    }
}

/// The pairing remembered for a screen (REQ-MON-003).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairingMemory {
    /// Paired with the DDC/CI display on this I²C bus and with this EDID.
    Display {
        bus: u32,
        edid_hash: String,
        /// The user chose it, rather than Kuantum's rules.
        by_user: bool,
    },
    /// The user chose "None (software brightness)".
    NoDisplay,
}

impl Settings {
    /// The settings as the text of `config.toml`.
    pub fn to_toml(&self) -> String {
        let file = File {
            difference_mode: self.difference_mode,
            own_keys: self.own_keys,
            saved_plasma_keys: self.saved_plasma_keys.clone(),
            screens: self.screens.iter().map(|(output, screen)| (output.clone(), FileScreen::from(screen))).collect(),
        };
        toml::to_string(&file).expect("settings always serialize to TOML")
    }

    /// Settings from the text of `config.toml`, with warnings for the
    /// parts that were replaced by defaults.
    pub fn from_toml(text: &str) -> Result<(Settings, Vec<String>), toml::de::Error> {
        let file: File = toml::from_str(text)?;
        let mut warnings = Vec::new();
        let screens = file
            .screens
            .into_iter()
            .map(|(output, screen)| {
                let range = screen.range(&output, &mut warnings);
                let settings =
                    ScreenSettings { name: screen.name, range, pairing: screen.pairing.map(PairingMemory::from) };
                (output, settings)
            })
            .collect();
        let settings = Settings {
            difference_mode: file.difference_mode,
            own_keys: file.own_keys,
            saved_plasma_keys: file.saved_plasma_keys,
            screens,
        };
        Ok((settings, warnings))
    }
}

/// `config.toml` as written on disk. Unknown keys are ignored, so a file
/// from a newer version still loads.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
struct File {
    difference_mode: DifferenceMode,
    own_keys: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    saved_plasma_keys: Option<BTreeMap<String, Vec<i32>>>,
    screens: BTreeMap<String, FileScreen>,
}

impl Default for File {
    fn default() -> Self {
        let defaults = Settings::default();
        File {
            difference_mode: defaults.difference_mode,
            own_keys: defaults.own_keys,
            saved_plasma_keys: None,
            screens: BTreeMap::new(),
        }
    }
}

/// A screen's table. The range is read as plain numbers, not as a
/// [`Range`], so an invalid range costs only this screen its range, not
/// the whole file.
#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case", default)]
struct FileScreen {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    min: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pairing: Option<FilePairing>,
}

impl FileScreen {
    /// The range this table gives, or the default range with a warning.
    fn range(&self, output: &str, warnings: &mut Vec<String>) -> Range {
        let min = self.min.unwrap_or(i64::from(Range::DEFAULT.min));
        let max = self.max.unwrap_or(i64::from(Range::DEFAULT.max));
        let checked =
            u8::try_from(min).ok().zip(u8::try_from(max).ok()).and_then(|(min, max)| Range::new(min, max).ok());
        checked.unwrap_or_else(|| {
            warnings.push(format!(
                "screen {output}: range {min}–{max} is invalid, using {}–{}",
                Range::DEFAULT.min,
                Range::DEFAULT.max
            ));
            Range::DEFAULT
        })
    }
}

impl From<&ScreenSettings> for FileScreen {
    fn from(screen: &ScreenSettings) -> Self {
        FileScreen {
            name: screen.name.clone(),
            min: Some(i64::from(screen.range.min)),
            max: Some(i64::from(screen.range.max)),
            pairing: screen.pairing.clone().map(FilePairing::from),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "kebab-case")]
enum FilePairing {
    Display {
        bus: u32,
        edid_hash: String,
        by_user: bool,
    },
    #[serde(rename = "none")]
    NoDisplay,
}

impl From<PairingMemory> for FilePairing {
    fn from(memory: PairingMemory) -> Self {
        match memory {
            PairingMemory::Display { bus, edid_hash, by_user } => FilePairing::Display { bus, edid_hash, by_user },
            PairingMemory::NoDisplay => FilePairing::NoDisplay,
        }
    }
}

impl From<FilePairing> for PairingMemory {
    fn from(pairing: FilePairing) -> Self {
        match pairing {
            FilePairing::Display { bus, edid_hash, by_user } => PairingMemory::Display { bus, edid_hash, by_user },
            FilePairing::NoDisplay => PairingMemory::NoDisplay,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(min: u8, max: u8) -> Range {
        Range::new(min, max).unwrap()
    }

    fn round_trip(settings: &Settings) -> Settings {
        let text = settings.to_toml();
        let (back, warnings) = Settings::from_toml(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert!(warnings.is_empty(), "{warnings:?}\n{text}");
        back
    }

    #[test]
    fn defaults_are_as_specified() {
        let s = Settings::default();
        assert_eq!(s.difference_mode, DifferenceMode::KeepGap);
        assert!(s.own_keys);
        assert_eq!(s.saved_plasma_keys, None);
        assert!(s.screens.is_empty());
        assert_eq!(Settings::from_toml("").unwrap(), (Settings::default(), vec![]));
    }

    #[test]
    fn full_settings_round_trip() {
        let mut screens = BTreeMap::new();
        screens.insert(
            "DP-2".to_string(),
            ScreenSettings {
                name: Some("Left".to_string()),
                range: range(10, 80),
                pairing: Some(PairingMemory::Display { bus: 8, edid_hash: "abc".to_string(), by_user: true }),
            },
        );
        screens.insert(
            "DP-3".to_string(),
            ScreenSettings { pairing: Some(PairingMemory::NoDisplay), ..ScreenSettings::default() },
        );
        let mut keys = BTreeMap::new();
        keys.insert("increase_screen_brightness".to_string(), vec![0x0100_00b8]);
        keys.insert("decrease_screen_brightness".to_string(), vec![0x0100_00b9, 0x0200_0000]);
        let settings = Settings {
            difference_mode: DifferenceMode::MatchDimmest,
            own_keys: false,
            saved_plasma_keys: Some(keys),
            screens,
        };
        assert_eq!(round_trip(&settings), settings);
    }

    #[test]
    fn odd_names_round_trip() {
        let mut settings = Settings::default();
        for (output, name) in [("DP-2", "Left \"main\""), ("HDMI-A-1", "Левый"), ("eDP-1", "a.b = [c] # d\n'e'\\")]
        {
            settings.screens.insert(
                output.to_string(),
                ScreenSettings { name: Some(name.to_string()), ..ScreenSettings::default() },
            );
        }
        assert_eq!(round_trip(&settings), settings);
    }

    #[test]
    fn unknown_keys_ignored() {
        let text = r#"
            difference-mode = "match-dimmest"
            future-setting = 3

            [future-table]
            x = 1

            [screens.DP-2]
            name = "Left"
            min = 10
            max = 80
            colour = "blue"
            pairing = { kind = "display", bus = 8, edid-hash = "abc", by-user = false, port = 2 }
        "#;
        let (settings, warnings) = Settings::from_toml(text).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(settings.difference_mode, DifferenceMode::MatchDimmest);
        assert_eq!(
            settings.screens["DP-2"],
            ScreenSettings {
                name: Some("Left".to_string()),
                range: range(10, 80),
                pairing: Some(PairingMemory::Display { bus: 8, edid_hash: "abc".to_string(), by_user: false }),
            }
        );
    }
}
