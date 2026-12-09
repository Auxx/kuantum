import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.plasma.plasmoid
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.workspace.dbus as DBus

PlasmoidItem {
    id: root

    readonly property string service: "org.hexmode.KuantumSpike"
    readonly property string objectPath: "/org/hexmode/KuantumSpike"

    property string stateJson: ""
    property int updates: 0
    property string log: ""

    function note(line) {
        root.log = new Date().toLocaleTimeString() + " " + line + "\n" + root.log;
    }

    function getState() {
        const started = Date.now();
        DBus.SessionBus.asyncCall({
            "service": root.service,
            "path": root.objectPath,
            "iface": root.service,
            "member": "GetState",
        }, (reply) => {
            root.stateJson = String(reply.value);
            note("GetState: " + root.stateJson.length + " chars, " + (Date.now() - started) + " ms");
        }, (reply) => note("GetState failed: " + reply.error.name + ": " + reply.error.message));
    }

    DBus.DBusServiceWatcher {
        id: watcher
        busType: DBus.BusType.Session
        watchedService: root.service
        onRegisteredChanged: root.note("service registered: " + registered)
    }

    DBus.Properties {
        id: props
        busType: DBus.BusType.Session
        service: root.service
        path: root.objectPath
        iface: root.service
        readonly property string version: properties.Version ? String(properties.Version) : "?"
    }

    DBus.SignalWatcher {
        busType: DBus.BusType.Session
        service: root.service
        path: root.objectPath
        iface: root.service
        function dbusStateChanged(json) {
            root.stateJson = String(json);
            root.updates++;
            root.note("StateChanged: " + root.stateJson.length + " chars");
        }
    }

    Plasmoid.icon: "video-display-brightness"
    toolTipMainText: "Kuantum Spike"
    toolTipSubText: "registered " + watcher.registered + ", " + root.stateJson.length + " chars"

    fullRepresentation: ColumnLayout {
        Layout.preferredWidth: 400
        Layout.preferredHeight: 300
        PlasmaComponents.Label { text: "Version: " + props.version }
        PlasmaComponents.Label { text: "Service registered: " + watcher.registered }
        PlasmaComponents.Label { text: "State: " + root.stateJson.length + " chars, " + root.updates + " StateChanged" }
        PlasmaComponents.Button { text: "GetState"; onClicked: root.getState() }
        QQC2.ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            PlasmaComponents.Label { text: root.log; font.family: "monospace" }
        }
    }

    Component.onCompleted: getState()
}
