//! Kuantum's service: brightness for Plasma's screens over DDC/CI and
//! Plasma's own display settings, served to the widget over D-Bus.

pub mod dbus;
pub mod ddc;
pub mod edid;
pub mod engine;
pub mod levels;
pub mod log;
pub mod pairing;
pub mod plasma;
pub mod settings;
pub mod state;
