//! Kuantum's settings file, `config.toml`: the difference mode, the KDE
//! Integration settings, Plasma's saved brightness keys, and per screen its
//! name, range and pairing memory (NF-3.3, NF-3.4, REQ-MON-003,
//! REQ-MON-004).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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
            difference_mode: Lenient::Ok(self.difference_mode),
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
                let pairing = screen
                    .pairing
                    .and_then(|p| p.or_warn(&format!("screen {output}: pairing"), &mut warnings))
                    .map(PairingMemory::from);
                let settings = ScreenSettings { name: screen.name, range, pairing };
                (output, settings)
            })
            .collect();
        let difference_mode = file.difference_mode.or_warn("difference-mode", &mut warnings).unwrap_or_default();
        let settings =
            Settings { difference_mode, own_keys: file.own_keys, saved_plasma_keys: file.saved_plasma_keys, screens };
        Ok((settings, warnings))
    }
}

/// The settings file's name inside [`config_dir`].
pub const FILE_NAME: &str = "config.toml";

/// The folder of the settings file: `KUANTUM_CONFIG_DIR` if set, else
/// `$XDG_CONFIG_HOME/kuantum`, else `~/.config/kuantum`. The home folder
/// comes from `HOME`, else the user database (D-Bus activation may start
/// the service without `HOME`); always absolute, so the file never lands
/// in whatever folder the service was started from.
pub fn config_dir() -> PathBuf {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(dir) = var("KUANTUM_CONFIG_DIR") {
        return dir;
    }
    let config_home = var("XDG_CONFIG_HOME")
        .filter(|dir| dir.is_absolute())
        .unwrap_or_else(|| home_dir().join(".config"));
    config_home.join("kuantum")
}

/// The user's home folder; the temporary folder in the unlikely case
/// neither `HOME` nor the user database gives an absolute one.
fn home_dir() -> PathBuf {
    std::env::home_dir().filter(|dir| dir.is_absolute()).unwrap_or_else(std::env::temp_dir)
}

/// The settings in `dir`. A missing file gives the defaults; a file that
/// can't be read or parsed is renamed to `config.toml.broken` and gives the
/// defaults (NF-3.3). Logs its warnings.
pub fn load(dir: &Path) -> Settings {
    let path = dir.join(FILE_NAME);
    let problem = match std::fs::read_to_string(&path) {
        Ok(text) => match Settings::from_toml(&text) {
            Ok((settings, warnings)) => {
                for warning in warnings {
                    tracing::warn!("{}: {warning}", path.display());
                }
                return settings;
            }
            Err(e) => e.to_string(),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Settings::default(),
        Err(e) => e.to_string(),
    };
    let broken = dir.join(format!("{FILE_NAME}.broken"));
    match std::fs::rename(&path, &broken) {
        Ok(()) => tracing::warn!(
            "{} can't be read, moved to {} and using defaults: {problem}",
            path.display(),
            broken.display()
        ),
        Err(e) => tracing::warn!(
            "{} can't be read, using defaults: {problem}; moving it to {} failed: {e}",
            path.display(),
            broken.display()
        ),
    }
    Settings::default()
}

/// Writes the settings to `dir`, creating it if needed, through a
/// temporary file renamed over `config.toml` (NF-3.4).
pub fn save(dir: &Path, settings: &Settings) -> std::io::Result<()> {
    use std::io::Write;

    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{FILE_NAME}.tmp"));
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(settings.to_toml().as_bytes())?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&tmp, dir.join(FILE_NAME))
}

/// `config.toml` as written on disk. Unknown keys are ignored, so a file
/// from a newer version still loads.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
struct File {
    difference_mode: Lenient<DifferenceMode>,
    own_keys: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    saved_plasma_keys: Option<BTreeMap<String, Vec<i32>>>,
    screens: BTreeMap<String, FileScreen>,
}

impl Default for File {
    fn default() -> Self {
        let defaults = Settings::default();
        File {
            difference_mode: Lenient::Ok(defaults.difference_mode),
            own_keys: defaults.own_keys,
            saved_plasma_keys: None,
            screens: BTreeMap::new(),
        }
    }
}

/// A value that may be one this version doesn't know (a newer version's
/// difference mode or pairing kind). It costs only that setting, with a
/// warning, rather than the whole file.
enum Lenient<T> {
    Ok(T),
    Unknown(String),
}

impl<T> Lenient<T> {
    /// The value, or `None` with a warning about `what`.
    fn or_warn(self, what: &str, warnings: &mut Vec<String>) -> Option<T> {
        match self {
            Lenient::Ok(value) => Some(value),
            Lenient::Unknown(problem) => {
                warnings.push(format!("{what}: {problem}, using the default"));
                None
            }
        }
    }
}

impl<'de, T: serde::de::DeserializeOwned> Deserialize<'de> for Lenient<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        Ok(match T::deserialize(value.clone()) {
            Ok(parsed) => Lenient::Ok(parsed),
            Err(e) => Lenient::Unknown(format!("{value} is not understood ({e})")),
        })
    }
}

impl<T: Serialize> Serialize for Lenient<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Lenient::Ok(value) => value.serialize(serializer),
            Lenient::Unknown(_) => Err(serde::ser::Error::custom("an unknown value is never written")),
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
    pairing: Option<Lenient<FilePairing>>,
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
            pairing: screen.pairing.clone().map(|p| Lenient::Ok(FilePairing::from(p))),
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

    #[test]
    fn unknown_values_fall_back_per_setting() {
        let text = r#"
            difference-mode = "match-brightest"
            own-keys = false

            [screens.DP-2]
            name = "Left"
            pairing = { kind = "by-serial", serial = "X" }

            [screens.DP-3]
            name = "Right"
            pairing = { kind = "display", bus = -1, edid-hash = "abc", by-user = true }
        "#;
        let (settings, warnings) = Settings::from_toml(text).unwrap();
        assert_eq!(settings.difference_mode, DifferenceMode::KeepGap);
        assert!(!settings.own_keys);
        assert_eq!(settings.screens["DP-2"].name.as_deref(), Some("Left"));
        assert_eq!(settings.screens["DP-2"].pairing, None);
        assert_eq!(settings.screens["DP-3"].name.as_deref(), Some("Right"));
        assert_eq!(settings.screens["DP-3"].pairing, None);
        assert_eq!(warnings.len(), 3, "{warnings:?}");
    }

    fn read(dir: &Path, name: &str) -> Option<String> {
        std::fs::read_to_string(dir.join(name)).ok()
    }

    #[test]
    fn missing_file_is_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), Settings::default());
        assert_eq!(read(dir.path(), "config.toml.broken"), None);
    }

    #[test]
    fn ac_nf_3_3_broken_file_is_set_aside() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("config.toml.broken"), "older").unwrap();
        std::fs::write(dir.path().join("config.toml"), "difference_mode = [").unwrap();
        assert_eq!(load(dir.path()), Settings::default());
        assert_eq!(read(dir.path(), "config.toml.broken").as_deref(), Some("difference_mode = ["));
        assert_eq!(read(dir.path(), "config.toml"), None);
    }

    #[test]
    fn ac_nf_3_3_file_not_utf8_is_set_aside() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("config.toml"), [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(load(dir.path()), Settings::default());
        assert!(dir.path().join("config.toml.broken").exists());
        assert!(!dir.path().join("config.toml").exists());
    }

    #[test]
    fn invalid_range_falls_back() {
        let dir = tempfile::tempdir().unwrap();
        let text = "[screens.DP-2]\nname = \"Left\"\nmin = 80\nmax = 10\n\n[screens.DP-3]\nmin = 300\nmax = 20\n";
        std::fs::write(dir.path().join("config.toml"), text).unwrap();
        let settings = load(dir.path());
        assert_eq!(settings.screens["DP-2"].name.as_deref(), Some("Left"));
        assert_eq!(settings.screens["DP-2"].range, Range::DEFAULT);
        assert_eq!(settings.screens["DP-3"].range, Range::DEFAULT);
        assert!(dir.path().join("config.toml").exists(), "a bad range is not a broken file");
        let (_, warnings) = Settings::from_toml(text).unwrap();
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert!(warnings[0].contains("DP-2"), "{warnings:?}");
    }

    #[test]
    fn ac_nf_3_4_save_then_load() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = Settings { difference_mode: DifferenceMode::MatchDimmest, ..Settings::default() };
        settings.screens.insert(
            "DP-2".to_string(),
            ScreenSettings {
                name: Some("Left".to_string()),
                range: range(5, 95),
                pairing: Some(PairingMemory::NoDisplay),
            },
        );
        save(dir.path(), &settings).unwrap();
        assert_eq!(load(dir.path()), settings);
        settings.own_keys = false;
        save(dir.path(), &settings).unwrap();
        assert_eq!(load(dir.path()), settings, "a second save replaces the file");
    }

    #[test]
    fn save_creates_folder() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("a/b/kuantum");
        save(&nested, &Settings::default()).unwrap();
        assert!(nested.join("config.toml").exists());
    }

    #[test]
    fn save_leaves_no_tmp_file() {
        let dir = tempfile::tempdir().unwrap();
        save(dir.path(), &Settings::default()).unwrap();
        let names: Vec<_> =
            std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        assert_eq!(names, vec!["config.toml".to_string()]);
    }

    /// Environment variables are process-wide: tests that set them take
    /// this lock.
    static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn with_env(vars: &[(&str, Option<&str>)], check: impl FnOnce()) {
        let _guard = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let old: Vec<_> = vars.iter().map(|(k, _)| (*k, std::env::var_os(k))).collect();
        for (k, v) in vars {
            // SAFETY: every test that touches the environment holds `ENV`.
            unsafe {
                match v {
                    Some(v) => std::env::set_var(k, v),
                    None => std::env::remove_var(k),
                }
            }
        }
        check();
        for (k, v) in old {
            // SAFETY: as above.
            unsafe {
                match v {
                    Some(v) => std::env::set_var(k, v),
                    None => std::env::remove_var(k),
                }
            }
        }
    }

    #[test]
    fn config_dir_honours_env() {
        let all = |kuantum, xdg, home| [("KUANTUM_CONFIG_DIR", kuantum), ("XDG_CONFIG_HOME", xdg), ("HOME", home)];
        with_env(&all(Some("/t/k"), Some("/t/x"), Some("/t/h")), || {
            assert_eq!(config_dir(), PathBuf::from("/t/k"));
        });
        with_env(&all(None, Some("/t/x"), Some("/t/h")), || {
            assert_eq!(config_dir(), PathBuf::from("/t/x/kuantum"));
        });
        with_env(&all(None, None, Some("/t/h")), || {
            assert_eq!(config_dir(), PathBuf::from("/t/h/.config/kuantum"));
        });
        with_env(&all(Some(""), Some(""), Some("/t/h")), || {
            assert_eq!(config_dir(), PathBuf::from("/t/h/.config/kuantum"), "empty means unset");
        });
    }

    #[test]
    fn config_dir_is_absolute_without_home() {
        let none = [("KUANTUM_CONFIG_DIR", None), ("XDG_CONFIG_HOME", None), ("HOME", None)];
        with_env(&none, || {
            let dir = config_dir();
            assert!(dir.is_absolute(), "{}", dir.display());
            assert!(dir.ends_with(".config/kuantum"), "{}", dir.display());
        });
        let relative = [("KUANTUM_CONFIG_DIR", None), ("XDG_CONFIG_HOME", None), ("HOME", Some("rel"))];
        with_env(&relative, || assert!(config_dir().is_absolute()));
    }
}
