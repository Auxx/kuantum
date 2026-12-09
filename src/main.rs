use std::process::ExitCode;

use kuantum::{dbus, log, state};
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::watch;
use zbus::fdo::{RequestNameFlags, RequestNameReply};

#[tokio::main]
async fn main() -> ExitCode {
    log::init();
    tracing::info!("Kuantum {} starting", env!("CARGO_PKG_VERSION"));

    let (_state_tx, state_rx) = watch::channel(state::empty_state_json());
    let conn = match serve(state_rx.clone()).await {
        Ok(conn) => conn,
        Err(err) => {
            tracing::error!("{err}");
            return ExitCode::FAILURE;
        }
    };
    tokio::spawn(dbus::emit_state_changes(conn, state_rx));

    if let Err(err) = wait_for_stop().await {
        tracing::error!("cannot wait for a stop signal: {err}");
        return ExitCode::FAILURE;
    }
    tracing::info!("stopping");
    ExitCode::SUCCESS
}

/// Serves the interface on the session bus and takes the bus name.
async fn serve(state: watch::Receiver<String>) -> Result<zbus::Connection, String> {
    let conn = zbus::connection::Builder::session()
        .and_then(|b| b.serve_at(dbus::OBJECT_PATH, dbus::KuantumInterface::new(state)))
        .map_err(|err| format!("cannot connect to the session bus: {err}"))?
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

/// Waits for SIGTERM or SIGINT.
async fn wait_for_stop() -> std::io::Result<()> {
    let mut term = signal(SignalKind::terminate())?;
    let mut int = signal(SignalKind::interrupt())?;
    tokio::select! {
        _ = term.recv() => {}
        _ = int.recv() => {}
    }
    Ok(())
}
