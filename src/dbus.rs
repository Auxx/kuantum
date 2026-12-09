//! Wires the service to the session bus (AC-MON-008.1 to 008.3). No logic
//! lives here: the state document comes from the engine through a watch
//! channel.

use futures_util::StreamExt;
use tokio::sync::watch;
use zbus::Connection;
use zbus::object_server::SignalEmitter;

/// The service's bus name.
pub const BUS_NAME: &str = "org.hexmode.Kuantum";
/// The object the interface is served at.
pub const OBJECT_PATH: &str = "/org/hexmode/Kuantum";
/// Raised when a method, signal or document field is removed or changes
/// meaning (AC-MON-008.2).
pub const INTERFACE_VERSION: u32 = 1;

/// The `org.hexmode.Kuantum1` interface.
pub struct KuantumInterface {
    state: watch::Receiver<String>,
}

impl KuantumInterface {
    pub fn new(state: watch::Receiver<String>) -> Self {
        Self { state }
    }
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
    use std::time::Duration;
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
        #[zbus(signal)]
        fn state_changed(&self, state: String) -> zbus::Result<()>;
    }

    /// A server serving the interface and a client, on a private
    /// peer-to-peer connection.
    async fn pair(state: watch::Receiver<String>) -> (Connection, KuantumProxy<'static>) {
        let (a, b) = UnixStream::pair().unwrap();
        let server = Builder::unix_stream(a)
            .server(zbus::Guid::generate())
            .unwrap()
            .p2p()
            .serve_at(OBJECT_PATH, KuantumInterface::new(state))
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
}
