use std::io::Write as _;
use std::process::ExitCode;

use kuantum::ddc::libddcutil::LibDdcutil;
use kuantum::ddc::{DdcBackend, DdcDisplay};
use kuantum::engine::{self, EngineHandle};
use kuantum::plasma::fake::FakePlasma;
use kuantum::plasma::wayland::WaylandPlasma;
use kuantum::plasma::{OutputChange, Plasma, PlasmaError, PlasmaScreen};
use kuantum::{dbus, log, plasma, settings};
use std::sync::Arc;
use tokio::signal::unix::{Signal, SignalKind, signal};
use tokio::sync::watch;
use zbus::fdo::{RequestNameFlags, RequestNameReply};

#[tokio::main]
async fn main() -> ExitCode {
    log::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--screens") => return print_screens().await,
        Some("--apply") => return apply(&args[1..]).await,
        Some("--displays") => return print_displays().await,
        _ => {}
    }
    tracing::info!("Kuantum {} starting", env!("CARGO_PKG_VERSION"));
    tracing::info!("libddcutil {}", LibDdcutil::get().version());

    // Caught from the start, so a stop during startup still exits cleanly.
    let (mut term, mut int) = match stop_signals() {
        Ok(signals) => signals,
        Err(err) => {
            tracing::error!("cannot catch stop signals: {err}");
            return ExitCode::FAILURE;
        }
    };

    // Without Plasma the service still runs, with no screens.
    let plasma = tokio::select! {
        connected = WaylandPlasma::connect() => connected.inspect_err(|err| tracing::error!("{err}")).ok().map(Arc::new),
        _ = term.recv() => return stopping(),
        _ = int.recv() => return stopping(),
    };
    // Plasma gone after it was there (KWin restarted, say): exit, so the
    // next D-Bus call starts a service that connects again.
    let plasma_gone = async {
        match &plasma {
            Some(plasma) => plasma::gone(plasma.screens()).await,
            None => std::future::pending().await,
        }
    };

    // Without Plasma, a Plasma with no screens. Without libddcutil (it
    // can't start), detection logs why and finds no displays.
    let screens: Arc<dyn Plasma> = match &plasma {
        Some(plasma) => plasma.clone(),
        None => Arc::new(FakePlasma::new(Vec::new())),
    };
    // The engine detects and saves nothing until the bus name is ours, so
    // a second Kuantum never touches the displays or the settings.
    let (engine, state_rx, starter) = engine::prepare(screens, LibDdcutil::get(), settings::config_dir());
    let conn = tokio::select! {
        served = serve(engine, state_rx.clone()) => match served {
            Ok(conn) => conn,
            Err(err) => {
                tracing::error!("{err}");
                return ExitCode::FAILURE;
            }
        },
        _ = term.recv() => return stopping(),
        _ = int.recv() => return stopping(),
    };
    starter.start();
    tokio::spawn(dbus::emit_state_changes(conn.clone(), state_rx));

    tokio::select! {
        _ = dbus::wait_for_disconnect(&conn) => {
            tracing::error!("lost the session bus");
            ExitCode::FAILURE
        }
        _ = plasma_gone => {
            tracing::error!("{}; stopping", PlasmaError::Gone);
            ExitCode::FAILURE
        }
        _ = term.recv() => stopping(),
        _ = int.recv() => stopping(),
    }
}

/// `kuantum --screens`: Plasma's screens as JSON on stdout, for checks
/// by hand.
async fn print_screens() -> ExitCode {
    let plasma = match WaylandPlasma::connect().await {
        Ok(plasma) => plasma,
        Err(err) => {
            tracing::error!("{err}");
            return ExitCode::FAILURE;
        }
    };
    let screens: Vec<PlasmaScreen> = plasma.screens().borrow().clone();
    print_json(&screens, "screens")
}

/// `kuantum --displays`: detects the DDC/CI displays and prints them as
/// JSON on stdout, for checks by hand.
async fn print_displays() -> ExitCode {
    let displays: Vec<DdcDisplay> = match tokio::task::spawn_blocking(|| LibDdcutil::get().detect()).await {
        Ok(displays) => displays,
        Err(err) => {
            tracing::error!("detection failed: {err}");
            return ExitCode::FAILURE;
        }
    };
    print_json(&displays, "displays")
}

/// Prints `value` as pretty JSON on stdout.
fn print_json(value: &impl serde::Serialize, what: &str) -> ExitCode {
    let json = match serde_json::to_string_pretty(value) {
        Ok(json) => json,
        Err(err) => {
            tracing::error!("cannot write the {what} as JSON: {err}");
            return ExitCode::FAILURE;
        }
    };
    match writeln!(std::io::stdout(), "{json}") {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            tracing::error!("cannot write the {what}: {err}");
            ExitCode::FAILURE
        }
    }
}

/// `kuantum --apply <output> <brightness|sdr|peak|hdr|ddc-ci> <value>`:
/// applies one change and prints the result, for checks by hand.
async fn apply(args: &[String]) -> ExitCode {
    let [output, what, value] = args else {
        tracing::error!("usage: kuantum --apply <output> <brightness|sdr|peak|hdr|ddc-ci> <value>");
        return ExitCode::FAILURE;
    };
    let change = match OutputChange::parse(what, value) {
        Ok(change) => change,
        Err(err) => {
            tracing::error!("{err}");
            return ExitCode::FAILURE;
        }
    };
    let plasma = match WaylandPlasma::connect().await {
        Ok(plasma) => plasma,
        Err(err) => {
            tracing::error!("{err}");
            return ExitCode::FAILURE;
        }
    };
    let result = plasma.apply(output, change).await.unwrap_or(Err(PlasmaError::Gone));
    let line = match &result {
        Ok(()) => format!("applied {change:?} to {output}"),
        Err(err) => err.to_string(),
    };
    let written = writeln!(std::io::stdout(), "{line}");
    if result.is_ok() && written.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn stopping() -> ExitCode {
    tracing::info!("stopping");
    ExitCode::SUCCESS
}

/// SIGTERM and SIGINT.
fn stop_signals() -> std::io::Result<(Signal, Signal)> {
    Ok((signal(SignalKind::terminate())?, signal(SignalKind::interrupt())?))
}

/// Serves the interface on the session bus and takes the bus name.
async fn serve(engine: EngineHandle, state: watch::Receiver<String>) -> Result<zbus::Connection, String> {
    let conn = zbus::connection::Builder::session()
        .map_err(|err| format!("cannot connect to the session bus: {err}"))?
        .serve_at(dbus::OBJECT_PATH, dbus::KuantumInterface::new(engine, state))
        .map_err(|err| format!("cannot serve {}: {err}", dbus::OBJECT_PATH))?
        .build()
        .await
        .map_err(|err| format!("cannot connect to the session bus: {err}"))?;
    let reply = conn.request_name_with_flags(dbus::BUS_NAME, RequestNameFlags::DoNotQueue.into()).await.map_err(
        |err| match err {
            zbus::Error::NameTaken => String::from("Kuantum is already running"),
            err => format!("cannot take the bus name {}: {err}", dbus::BUS_NAME),
        },
    )?;
    match reply {
        RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner => {
            tracing::info!("serving {} on the session bus", dbus::BUS_NAME);
            Ok(conn)
        }
        RequestNameReply::Exists | RequestNameReply::InQueue => Err(String::from("Kuantum is already running")),
    }
}
