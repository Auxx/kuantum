use std::io::Write as _;
use std::process::ExitCode;

use kuantum::plasma::wayland::WaylandPlasma;
use kuantum::plasma::{Plasma, PlasmaScreen};
use kuantum::{dbus, log, state};
use tokio::signal::unix::{Signal, SignalKind, signal};
use tokio::sync::watch;
use zbus::fdo::{RequestNameFlags, RequestNameReply};

#[tokio::main]
async fn main() -> ExitCode {
    log::init();
    if std::env::args().nth(1).as_deref() == Some("--screens") {
        return print_screens().await;
    }
    tracing::info!("Kuantum {} starting", env!("CARGO_PKG_VERSION"));

    // Caught from the start, so a stop during startup still exits cleanly.
    let (mut term, mut int) = match stop_signals() {
        Ok(signals) => signals,
        Err(err) => {
            tracing::error!("cannot catch stop signals: {err}");
            return ExitCode::FAILURE;
        }
    };

    // Without Plasma the service still runs, with no screens.
    let _plasma = match tokio::task::spawn_blocking(WaylandPlasma::connect).await {
        Ok(Ok(plasma)) => Some(plasma),
        Ok(Err(err)) => {
            tracing::error!("{err}");
            None
        }
        Err(err) => {
            tracing::error!("cannot read Plasma's screens: {err}");
            None
        }
    };

    let (_state_tx, state_rx) = watch::channel(state::empty_state_json());
    let conn = tokio::select! {
        served = serve(state_rx.clone()) => match served {
            Ok(conn) => conn,
            Err(err) => {
                tracing::error!("{err}");
                return ExitCode::FAILURE;
            }
        },
        _ = term.recv() => return stopping(),
        _ = int.recv() => return stopping(),
    };
    tokio::spawn(dbus::emit_state_changes(conn.clone(), state_rx));

    tokio::select! {
        _ = dbus::wait_for_disconnect(&conn) => {
            tracing::error!("lost the session bus");
            ExitCode::FAILURE
        }
        _ = term.recv() => stopping(),
        _ = int.recv() => stopping(),
    }
}

/// `kuantum --screens`: Plasma's screens as JSON on stdout, for checks
/// by hand.
async fn print_screens() -> ExitCode {
    let plasma = match tokio::task::spawn_blocking(WaylandPlasma::connect).await {
        Ok(Ok(plasma)) => plasma,
        Ok(Err(err)) => {
            tracing::error!("{err}");
            return ExitCode::FAILURE;
        }
        Err(err) => {
            tracing::error!("cannot read Plasma's screens: {err}");
            return ExitCode::FAILURE;
        }
    };
    let screens: Vec<PlasmaScreen> = plasma.screens().borrow().clone();
    let json = serde_json::to_string_pretty(&screens).unwrap_or_else(|err| format!("{{\"error\": \"{err}\"}}"));
    match writeln!(std::io::stdout(), "{json}") {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            tracing::error!("cannot write the screens: {err}");
            ExitCode::FAILURE
        }
    }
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
async fn serve(state: watch::Receiver<String>) -> Result<zbus::Connection, String> {
    let conn = zbus::connection::Builder::session()
        .map_err(|err| format!("cannot connect to the session bus: {err}"))?
        .serve_at(dbus::OBJECT_PATH, dbus::KuantumInterface::new(state))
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
