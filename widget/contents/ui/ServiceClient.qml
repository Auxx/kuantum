/*
 * The widget's only connection to the service (D-1.2, D-1.4). It reads the
 * service's versions and state document, follows StateChanged, restarts the
 * service through D-Bus activation when its name disappears, and sends
 * requests. Everything else in the widget reads `state` and `status` and
 * calls `call()`.
 */
import QtQuick
import org.kde.plasma.workspace.dbus as DBus

QtObject {
    id: client

    // The interface version this widget is written for (AC-POP-007.2).
    readonly property int interfaceVersion: 1

    // The parsed state document (REQ-MON-008), or null before the first one.
    property var state: null
    // "connecting" until the first answer, then "ready", "notRunning" or
    // "mismatch" (REQ-POP-007).
    property string status: "connecting"
    // The service's `Version`, "" when it reports none.
    property string serviceVersion: ""

    // A request failed; `args` are the request's arguments, `message` the
    // service's or the bus' text.
    signal callFailed(string method, var args, string message)

    readonly property string service: "org.hexmode.Kuantum"
    readonly property string objectPath: "/org/hexmode/Kuantum"
    readonly property string iface: "org.hexmode.Kuantum1"

    // The D-Bus signature of each request's arguments, as one struct
    // (technical checks § 3). Requests without arguments have none.
    readonly property var signatures: ({
        "SetLevel": "(si)",
        "BeginAllDrag": "",
        "SetAllLevel": "(i)",
        "Refresh": "",
        "SetSoftwareBrightness": "(si)",
        "SetHdrPeak": "(si)",
        "SetHdrNormal": "(si)",
        "SetHdr": "(sb)"
    })

    // Restarts after the name disappeared, at most 3 a minute (AC-POP-007.1).
    readonly property int restartsPerMinute: 3
    property var restartTimes: []

    // Raised by every StateChanged; a GetState reply sent before the latest
    // signal is older than it and is dropped.
    property int stateGeneration: 0
    property bool connectPending: false
    // Raised by every connect(); replies to an older one are dropped, so a late
    // answer from before a restart can't undo a newer one.
    property int attempt: 0

    // Calls the service unless a call is already on its way: when the widget
    // loads, when the name appears again and when the popup opens.
    function reconnect() {
        if (connectPending || status === "ready") {
            return;
        }
        connect();
    }

    // Sends a request. Logs and reports a failure; sends nothing unless the
    // service is ready (no requests while the versions don't match).
    function call(method, args) {
        if (status !== "ready") {
            console.warn("Kuantum: not sending", method, "while the service is", status);
            return;
        }
        if (!(method in signatures)) {
            console.warn("Kuantum: unknown request", method);
            return;
        }
        const message = {
            "service": service,
            "path": objectPath,
            "iface": iface,
            "member": method,
            "arguments": args || []
        };
        if (signatures[method] !== "") {
            message.signature = signatures[method];
        }
        DBus.SessionBus.asyncCall(message, reply => {}, reply => {
            const text = reply.error.name + ": " + reply.error.message;
            console.warn("Kuantum:", method, "failed:", text);
            client.callFailed(method, args || [], reply.error.message);
        });
    }

    // Reads the versions, then the state document. Either call starts the
    // service through D-Bus activation if it isn't running (D-1.2).
    function connect() {
        const current = ++attempt;
        connectPending = true;
        if (status === "notRunning") {
            status = "connecting";
        }
        DBus.SessionBus.asyncCall({
            "service": service,
            "path": objectPath,
            "iface": "org.freedesktop.DBus.Properties",
            "member": "GetAll",
            "arguments": [iface],
            "signature": "(s)"
        }, reply => {
            if (current !== client.attempt) {
                return;
            }
            const properties = reply.value || {};
            client.serviceVersion = properties.Version !== undefined ? String(properties.Version) : "";
            if (properties.InterfaceVersion === undefined || Number(properties.InterfaceVersion) !== client.interfaceVersion) {
                console.warn("Kuantum: the service has interface version", properties.InterfaceVersion, "but the widget expects", client.interfaceVersion);
                client.connectPending = false;
                client.status = "mismatch";
                return;
            }
            client.fetchState(current);
        }, reply => client.failed(current, "reading the service's versions", reply.error.name + ": " + reply.error.message));
    }

    function fetchState(current) {
        const generation = stateGeneration;
        DBus.SessionBus.asyncCall({
            "service": service,
            "path": objectPath,
            "iface": iface,
            "member": "GetState"
        }, reply => {
            if (current !== client.attempt) {
                return;
            }
            if (generation === client.stateGeneration) {
                client.setState(reply.value);
            }
            if (client.state === null) {
                // Only an invalid first document (a bug) gets here; the popup
                // says so rather than spinning, and tries again when it opens.
                client.failed(current, "GetState", "no valid state document");
                return;
            }
            client.connectPending = false;
            client.status = "ready";
        }, reply => client.failed(current, "GetState", reply.error.name + ": " + reply.error.message));
    }

    function failed(current, what, why) {
        if (current !== attempt) {
            return;
        }
        console.warn("Kuantum:", what, "failed:", why);
        connectPending = false;
        status = "notRunning";
    }

    // Parses a state document; an invalid one (a bug) is logged and the
    // previous state kept.
    function setState(json) {
        try {
            state = JSON.parse(String(json));
        } catch (error) {
            console.warn("Kuantum: invalid state document:", error);
        }
    }

    // The service's name went away: call it again, which restarts it, at most
    // 3 times a minute; past that, say it isn't running (AC-POP-007.1). This
    // runs even when a call already failed: a crash can answer the pending
    // call before the name goes.
    function serviceGone() {
        const now = Date.now();
        restartTimes = restartTimes.filter(time => now - time < 60000);
        if (restartTimes.length >= restartsPerMinute) {
            console.warn("Kuantum: the service stopped", restartsPerMinute, "times in a minute; not restarting it");
            ++attempt;
            connectPending = false;
            status = "notRunning";
            return;
        }
        restartTimes = restartTimes.concat([now]);
        // A ready popup stays ready, with the last state, while the restart is
        // on its way; only a failed call changes the status.
        connect();
    }

    readonly property DBus.DBusServiceWatcher watcher: DBus.DBusServiceWatcher {
        busType: DBus.BusType.Session
        watchedService: client.service
        onRegisteredChanged: {
            if (registered) {
                client.reconnect();
            } else {
                client.serviceGone();
            }
        }
    }

    readonly property DBus.SignalWatcher signalWatcher: DBus.SignalWatcher {
        busType: DBus.BusType.Session
        service: client.service
        path: client.objectPath
        iface: client.iface

        function dbusStateChanged(json) {
            if (client.status === "mismatch") {
                return;
            }
            client.stateGeneration++;
            client.setState(json);
        }
    }

    Component.onCompleted: reconnect()
}
