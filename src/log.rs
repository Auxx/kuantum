//! The service's log: to stderr, one line per event, with a level
//! (NF-2.1, NF-2.5).

use std::io::IsTerminal;

use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::time::Uptime;

/// The filter directives: Kuantum's own debug lines only when asked for.
fn directives(debug: bool) -> &'static str {
    if debug { "info,kuantum=debug" } else { "info" }
}

/// Starts logging to stderr: time since start, level, message, coloured
/// only on a terminal (the journal gets plain text). Debug lines
/// are written when `KUANTUM_DEBUG` is set to any value.
pub fn init() {
    let debug = std::env::var_os("KUANTUM_DEBUG").is_some();
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal())
        .with_timer(Uptime::default())
        .with_target(false)
        .with_env_filter(EnvFilter::new(directives(debug)))
        .init();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_by_default() {
        assert_eq!(directives(false), "info");
    }

    #[test]
    fn debug_for_kuantum_when_asked() {
        assert_eq!(directives(true), "info,kuantum=debug");
    }
}
