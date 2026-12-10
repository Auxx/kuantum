//! DDC/CI displays: what detection finds, and the brightness (VCP feature
//! `0x10`) of each one (REQ-MON-002).
//!
//! Every call here blocks (a read takes about 43 ms, detection about half a
//! second): call them from a worker thread or `spawn_blocking`, never on
//! the async runtime.

pub mod fake;
mod ffi;
pub mod libddcutil;
pub mod worker;

use std::fmt;

use serde::Serialize;

/// One display libddcutil found, identified by its I²C bus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DdcDisplay {
    /// The `N` of `/dev/i2c-N`.
    pub bus: u32,
    /// The EDID's three-letter manufacturer ID (`HKC`).
    pub mfg: String,
    pub model: String,
    pub serial: String,
    /// `edid::hash` of the EDID's base block.
    pub edid_hash: String,
    /// The screen's output name, only when libddcutil found it by bus
    /// number; a connector it guessed from the EDID is no evidence.
    pub connector: Option<String>,
    /// The display answered a read of `0x10` at detection.
    pub usable: bool,
    /// Why the display isn't usable.
    pub error: Option<String>,
    /// Valid when `usable`.
    pub brightness: u16,
    /// Valid when `usable`; may be 0 on a broken monitor.
    pub max_brightness: u16,
}

/// Why a DDC/CI call failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DdcError {
    /// `/dev/i2c-N` can't be opened for lack of permission.
    Permission(String),
    /// The display didn't answer, or is gone.
    NoReply(String),
    Other(String),
}

impl fmt::Display for DdcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DdcError::Permission(reason) => {
                write!(f, "no permission for DDC/CI ({reason}); see README, Monitor permissions")
            }
            DdcError::NoReply(reason) => write!(f, "the display didn't answer ({reason})"),
            DdcError::Other(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for DdcError {}

/// Finds and opens DDC/CI displays. Blocking: see the module's note.
pub trait DdcBackend: Send + Sync + 'static {
    /// Detects the displays, again on every call after the first. Handles
    /// from before refuse every call (`NoReply`): open new ones.
    fn detect(&self) -> Vec<DdcDisplay>;
    /// A handle to the display on `/dev/i2c-<bus>` from the last
    /// detection; fails for a display that wasn't usable there.
    fn open(&self, bus: u32) -> Result<Box<dyn DdcHandle>, DdcError>;
}

/// A display to read and write, from any thread; several handles to one
/// display take turns. Blocking: see the module's note.
pub trait DdcHandle: Send + 'static {
    /// The brightness as `(current, max)`.
    fn read_brightness(&mut self) -> Result<(u16, u16), DdcError>;
    /// Sets the brightness, without reading it back.
    fn write_brightness(&mut self, value: u16) -> Result<(), DdcError>;
}

/// The output name in libddcutil's DRM connector name: `card1-DP-2` →
/// `DP-2`; `None` for an empty name.
pub fn connector_from_drm(name: &str) -> Option<String> {
    let output = match name.split_once('-') {
        Some((card, output)) if card.starts_with("card") && card[4..].bytes().all(|b| b.is_ascii_digit()) => output,
        _ => name,
    };
    (!output.is_empty()).then(|| output.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connector_from_drm_cases() {
        assert_eq!(connector_from_drm("card1-DP-2").as_deref(), Some("DP-2"));
        assert_eq!(connector_from_drm("card0-HDMI-A-1").as_deref(), Some("HDMI-A-1"));
        assert_eq!(connector_from_drm(""), None);
        assert_eq!(connector_from_drm("DP-3").as_deref(), Some("DP-3"));
    }
}
