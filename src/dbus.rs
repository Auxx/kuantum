//! Wires the service to the session bus (AC-MON-008.1 to 008.5). No logic
//! lives here: requests go to the engine, and the state document comes from
//! it through a watch channel.

use futures_util::StreamExt;
use tokio::sync::watch;
use zbus::Connection;
use zbus::object_server::SignalEmitter;

use crate::engine::{EngineError, EngineHandle};

/// The service's bus name.
pub const BUS_NAME: &str = "org.hexmode.Kuantum";
/// The object the interface is served at.
pub const OBJECT_PATH: &str = "/org/hexmode/Kuantum";
/// Raised when a method, signal or document field is removed or changes
/// meaning (AC-MON-008.2).
pub const INTERFACE_VERSION: u32 = 1;

/// The `org.hexmode.Kuantum1` interface.
pub struct KuantumInterface {
    engine: EngineHandle,
    state: watch::Receiver<String>,
}

impl KuantumInterface {
    pub fn new(engine: EngineHandle, state: watch::Receiver<String>) -> Self {
        Self { engine, state }
    }
}

/// A refusal as the D-Bus error `InvalidArgs` with its message
/// (AC-MON-008.5).
fn refused(err: EngineError) -> zbus::fdo::Error {
    zbus::fdo::Error::InvalidArgs(err.to_string())
}

#[zbus::interface(name = "org.hexmode.Kuantum1")]
impl KuantumInterface {
    /// Kuantum's version, as in `Cargo.toml`.
    #[zbus(property)]
    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    /// The interface's version.
    #[zbus(property)]
    fn interface_version(&self) -> u32 {
        INTERFACE_VERSION
    }

    /// The current state document.
    fn get_state(&self) -> String {
        self.state.borrow().clone()
    }

    /// Sets one screen's main slider to a level 0–100.
    async fn set_level(&self, output: &str, level: i32) -> zbus::fdo::Result<()> {
        self.engine.set_level(output, level).await.map_err(refused)
    }

    /// Starts a drag of the All monitors slider from the current levels.
    async fn begin_all_drag(&self) {
        self.engine.begin_all_drag().await;
    }

    /// Moves the All monitors slider to a level 0–100.
    async fn set_all_level(&self, level: i32) -> zbus::fdo::Result<()> {
        self.engine.set_all_level(level).await.map_err(refused)
    }

    /// Reads every DDC/CI screen's brightness again, in the background.
    async fn refresh(&self) {
        self.engine.refresh().await;
    }

    /// Sets software brightness (or the backlight) to a percent 0–100.
    async fn set_software_brightness(&self, output: &str, percent: i32) -> zbus::fdo::Result<()> {
        self.engine.set_software(output, percent).await.map_err(refused)
    }

    /// Sets HDR peak brightness, nits.
    async fn set_hdr_peak(&self, output: &str, nits: i32) -> zbus::fdo::Result<()> {
        self.engine.set_hdr_peak(output, nits).await.map_err(refused)
    }

    /// Sets HDR normal brightness, nits.
    async fn set_hdr_normal(&self, output: &str, nits: i32) -> zbus::fdo::Result<()> {
        self.engine.set_hdr_normal(output, nits).await.map_err(refused)
    }

    /// Turns HDR on or off.
    async fn set_hdr(&self, output: &str, on: bool) -> zbus::fdo::Result<()> {
        self.engine.set_hdr(output, on).await.map_err(refused)
    }

    /// Sent with the new state document each time it changes.
    #[zbus(signal)]
    async fn state_changed(emitter: &SignalEmitter<'_>, state: &str) -> zbus::Result<()>;
}

/// Sends `StateChanged` on `conn` for every new state document, until the
/// sender is dropped. A document identical to the last one sent is skipped.
pub async fn emit_state_changes(conn: Connection, mut state: watch::Receiver<String>) {
    let emitter = match SignalEmitter::new(&conn, OBJECT_PATH) {
        Ok(emitter) => emitter,
        Err(err) => {
            tracing::error!("cannot send StateChanged: {err}");
            return;
        }
    };
    let mut last: Option<String> = None;
    while state.changed().await.is_ok() {
        let doc = state.borrow_and_update().clone();
        if last.as_ref() == Some(&doc) {
            continue;
        }
        last = Some(doc.clone());
        if let Err(err) = KuantumInterface::state_changed(&emitter, &doc).await {
            tracing::warn!("sending StateChanged failed: {err}");
        }
    }
}

/// Returns when `conn` is closed: the bus went away or the peer hung up.
pub async fn wait_for_disconnect(conn: &Connection) {
    // The stream sees every message and ends when the connection closes;
    // draining it keeps zbus from waiting on a full queue.
    let mut messages = zbus::MessageStream::from(conn);
    while messages.next().await.is_some() {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ddc::fake::{FakeDdc, FakeDisplay};
    use crate::engine;
    use crate::plasma::PlasmaScreen;
    use crate::plasma::fake::FakePlasma;
    use std::sync::Arc;
    use std::time::Duration;
    use tempfile::TempDir;
    use tokio::net::UnixStream;
    use zbus::connection::Builder;
    use zbus::proxy::CacheProperties;

    #[zbus::proxy(interface = "org.hexmode.Kuantum1", default_path = "/org/hexmode/Kuantum")]
    trait Kuantum {
        #[zbus(property)]
        fn version(&self) -> zbus::Result<String>;
        #[zbus(property)]
        fn interface_version(&self) -> zbus::Result<u32>;
        fn get_state(&self) -> zbus::Result<String>;
        fn set_level(&self, output: &str, level: i32) -> zbus::Result<()>;
        fn begin_all_drag(&self) -> zbus::Result<()>;
        fn set_all_level(&self, level: i32) -> zbus::Result<()>;
        fn refresh(&self) -> zbus::Result<()>;
        fn set_software_brightness(&self, output: &str, percent: i32) -> zbus::Result<()>;
        fn set_hdr_peak(&self, output: &str, nits: i32) -> zbus::Result<()>;
        fn set_hdr_normal(&self, output: &str, nits: i32) -> zbus::Result<()>;
        fn set_hdr(&self, output: &str, on: bool) -> zbus::Result<()>;
        #[zbus(signal)]
        fn state_changed(&self, state: String) -> zbus::Result<()>;
    }

    /// A server serving the interface and a client, on a private
    /// peer-to-peer connection.
    async fn pair(state: watch::Receiver<String>) -> (Connection, KuantumProxy<'static>) {
        // The engine of a machine without screens; the tests set the
        // document themselves.
        // No screens, so it never writes its settings.
        let dir = TempDir::new().unwrap();
        let (engine, _) =
            engine::start(Arc::new(FakePlasma::new(vec![])), Arc::new(FakeDdc::default()), dir.path().to_owned());
        pair_with(engine, state).await
    }

    async fn pair_with(engine: EngineHandle, state: watch::Receiver<String>) -> (Connection, KuantumProxy<'static>) {
        let (a, b) = UnixStream::pair().unwrap();
        let server = Builder::unix_stream(a)
            .server(zbus::Guid::generate())
            .unwrap()
            .p2p()
            .serve_at(OBJECT_PATH, KuantumInterface::new(engine, state))
            .unwrap()
            .build();
        let client = Builder::unix_stream(b).p2p().build();
        let (server, client) = tokio::try_join!(server, client).unwrap();
        let proxy = KuantumProxy::builder(&client)
            .destination(BUS_NAME)
            .unwrap()
            .cache_properties(CacheProperties::No)
            .build()
            .await
            .unwrap();
        (server, proxy)
    }

    #[tokio::test]
    async fn ac_mon_008_2_version_and_interface_version() {
        let (_tx, rx) = watch::channel(String::from("{}"));
        let (_server, proxy) = pair(rx).await;
        assert_eq!(proxy.version().await.unwrap(), env!("CARGO_PKG_VERSION"));
        assert_eq!(proxy.interface_version().await.unwrap(), 1);
    }

    #[tokio::test]
    async fn ac_mon_008_3_get_state_returns_current_document() {
        let (tx, rx) = watch::channel(String::from("{}"));
        let (_server, proxy) = pair(rx).await;
        tx.send(String::from("{\"a\":1}")).unwrap();
        assert_eq!(proxy.get_state().await.unwrap(), "{\"a\":1}");
    }

    #[tokio::test]
    async fn ac_mon_008_3_state_changed_signal() {
        let (tx, rx) = watch::channel(String::from("{}"));
        let (server, proxy) = pair(rx.clone()).await;
        let mut signals = proxy.receive_state_changed().await.unwrap();
        tokio::spawn(emit_state_changes(server, rx));
        tx.send(String::from("{\"a\":2}")).unwrap();

        let first =
            tokio::time::timeout(Duration::from_secs(2), signals.next()).await.expect("no StateChanged").unwrap();
        assert_eq!(first.args().unwrap().state, "{\"a\":2}");
        let second = tokio::time::timeout(Duration::from_millis(200), signals.next()).await;
        assert!(second.is_err(), "more than one StateChanged");
    }

    #[tokio::test]
    async fn ac_mon_008_3_no_state_changed_for_identical_document() {
        let (tx, rx) = watch::channel(String::from("{}"));
        let (server, proxy) = pair(rx.clone()).await;
        let mut signals = proxy.receive_state_changed().await.unwrap();
        tokio::spawn(emit_state_changes(server, rx));

        tx.send(String::from("{\"a\":3}")).unwrap();
        tokio::time::timeout(Duration::from_secs(2), signals.next()).await.expect("no StateChanged").unwrap();
        tx.send(String::from("{\"a\":3}")).unwrap();
        let again = tokio::time::timeout(Duration::from_millis(200), signals.next()).await;
        assert!(again.is_err(), "StateChanged for an unchanged document");
    }

    #[tokio::test]
    async fn wait_for_disconnect_returns_when_the_peer_hangs_up() {
        let (_tx, rx) = watch::channel(String::from("{}"));
        let (server, proxy) = pair(rx).await;
        let client = proxy.inner().connection().clone();
        drop(proxy);
        drop(client);
        tokio::time::timeout(Duration::from_secs(2), wait_for_disconnect(&server))
            .await
            .expect("disconnect not noticed");
    }

    /// The owner's machine behind the interface.
    async fn owners_machine() -> (FakeDdc, Connection, KuantumProxy<'static>, watch::Receiver<String>, TempDir) {
        let plasma = Arc::new(FakePlasma::new(vec![PlasmaScreen::test("DP-2"), PlasmaScreen::test("DP-3")]));
        let ddc = FakeDdc::new(vec![FakeDisplay::new(8), FakeDisplay::new(9)]);
        // Slower than nothing, so a test that doesn't wait for detection
        // fails every time rather than on a slow machine only.
        ddc.set_detect_delay(Duration::from_millis(50));
        let dir = TempDir::new().unwrap();
        let (engine, mut state) = engine::start(plasma, Arc::new(ddc.clone()), dir.path().to_owned());
        // Requests for a screen still detecting are refused (AC-MON-002.4).
        let detected = |doc: &String| {
            let doc: serde_json::Value = serde_json::from_str(doc).unwrap();
            doc["screens"].as_array().unwrap().iter().all(|s| s["detecting"] == false)
        };
        tokio::time::timeout(Duration::from_secs(5), state.wait_for(detected))
            .await
            .expect("detection never ended")
            .unwrap();
        let (server, proxy) = pair_with(engine, state.clone()).await;
        (ddc, server, proxy, state, dir)
    }

    #[tokio::test]
    async fn ac_mon_008_4_set_level_over_dbus() {
        let (ddc, server, proxy, state, _dir) = owners_machine().await;
        let mut signals = proxy.receive_state_changed().await.unwrap();
        tokio::spawn(emit_state_changes(server, state));
        proxy.set_level("DP-2", 20).await.unwrap();
        let level = |doc: &str| serde_json::from_str::<serde_json::Value>(doc).unwrap()["screens"][0]["level"].clone();
        assert_eq!(level(&proxy.get_state().await.unwrap()), 20);
        loop {
            let signal = tokio::time::timeout(Duration::from_secs(2), signals.next()).await.expect("no StateChanged");
            if level(&signal.unwrap().args().unwrap().state) == 20 {
                break;
            }
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while ddc.writes(8).last() != Some(&20) {
            assert!(std::time::Instant::now() < deadline, "no write: {:?}", ddc.writes(8));
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    #[tokio::test]
    async fn ac_mon_008_4_drag_and_refresh_over_dbus() {
        let (ddc, _server, proxy, _state, _dir) = owners_machine().await;
        proxy.begin_all_drag().await.unwrap();
        proxy.set_all_level(70).await.unwrap();
        let levels = |doc: &str| {
            let doc: serde_json::Value = serde_json::from_str(doc).unwrap();
            (doc["screens"][0]["level"].clone(), doc["screens"][1]["level"].clone())
        };
        assert_eq!(levels(&proxy.get_state().await.unwrap()), (70.into(), 70.into()));
        proxy.refresh().await.unwrap();
        assert!(ddc.writes(9).len() <= 1);
    }

    #[tokio::test]
    async fn ac_mon_008_5_refusal_is_dbus_error() {
        let (_ddc, _server, proxy, _state, _dir) = owners_machine().await;
        let before = proxy.get_state().await.unwrap();
        for (result, message) in [
            (proxy.set_level("HDMI-9", 10).await, "No screen HDMI-9"),
            (proxy.set_level("DP-2", 101).await, "Level must be 0 to 100"),
            (proxy.set_all_level(-5).await, "Level must be 0 to 100"),
        ] {
            match result {
                Err(zbus::Error::MethodError(name, text, _)) => {
                    assert_eq!(name.as_str(), "org.freedesktop.DBus.Error.InvalidArgs");
                    assert_eq!(text.as_deref(), Some(message));
                }
                other => panic!("expected InvalidArgs, got {other:?}"),
            }
        }
        assert_eq!(proxy.get_state().await.unwrap(), before);
    }

    #[tokio::test]
    async fn ac_mon_008_4_set_hdr_over_dbus() {
        let (_ddc, _server, proxy, _state, _dir) = owners_machine().await;
        let screen = |doc: &str| serde_json::from_str::<serde_json::Value>(doc).unwrap()["screens"][0].clone();
        proxy.set_hdr_peak("DP-2", 600).await.unwrap();
        proxy.set_hdr_normal("DP-2", 250).await.unwrap();
        proxy.set_software_brightness("DP-2", 70).await.unwrap();
        let doc = screen(&proxy.get_state().await.unwrap());
        assert_eq!((doc["hdr"]["peak"].clone(), doc["hdr"]["normal"].clone()), (600.into(), 250.into()));
        assert_eq!(doc["software"]["percent"], 70);
        proxy.set_hdr("DP-2", false).await.unwrap();
        assert_eq!(screen(&proxy.get_state().await.unwrap())["hdr"]["on"], false);
        match proxy.set_hdr_peak("DP-2", 600).await {
            Err(zbus::Error::MethodError(name, text, _)) => {
                assert_eq!(name.as_str(), "org.freedesktop.DBus.Error.InvalidArgs");
                assert_eq!(text.as_deref(), Some("HDR is off on DP-2"));
            }
            other => panic!("expected InvalidArgs, got {other:?}"),
        }
    }
}
