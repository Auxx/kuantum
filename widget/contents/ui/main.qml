/*
 * Kuantum's tray widget: the tray icon and the popup. One ServiceClient is
 * shared by everything in the widget (D-1.4).
 */
pragma ComponentBehavior: Bound

import QtQuick
import org.kde.plasma.plasmoid
import org.kde.kirigami as Kirigami

PlasmoidItem {
    id: root

    readonly property ServiceClient client: serviceClient

    ServiceClient {
        id: serviceClient
    }

    Plasmoid.icon: "brightness-high"

    readonly property var screens: serviceClient.state !== null ? (serviceClient.state.screens || []) : []

    // The first line of the message the popup shows instead of sliders
    // (REQ-POP-007), "" while it shows sliders or the busy indicator.
    readonly property string popupMessage: {
        switch (serviceClient.status) {
        case "notRunning":
            return i18n("Kuantum's service isn't running");
        case "mismatch":
            return i18n("Kuantum's widget and service don't match");
        case "ready":
            return screens.length === 0 ? i18n("No screens found") : "";
        default:
            return "";
        }
    }

    // The title, then one line per screen, or the popup's message; the title
    // only until the service first answers (REQ-POP-006).
    toolTipMainText: Plasmoid.title
    toolTipSubText: {
        if (serviceClient.status !== "ready" || popupMessage !== "") {
            return popupMessage;
        }
        return screens.map(screen => i18nc("tooltip line: a screen's name and its level", "%1: %2", screen.name, screen.level === null || screen.level === undefined ? i18nc("tooltip: a screen's level isn't known", "—") : String(screen.level))).join("\n");
    }
    toolTipTextFormat: Text.PlainText

    compactRepresentation: Kirigami.Icon {
        source: Plasmoid.icon
        active: compactMouse.containsMouse

        MouseArea {
            id: compactMouse

            anchors.fill: parent
            hoverEnabled: true
            onClicked: root.expanded = !root.expanded
        }
    }

    fullRepresentation: FullRepresentation {
        client: root.client
        // qmllint disable unresolved-type
        widgetVersion: Plasmoid.metaData.version
        // qmllint enable unresolved-type
    }

    // Opening the popup reads every screen's brightness again, so a change
    // made with the monitor's own buttons shows (AC-POP-005.7), or calls the
    // service again if it wasn't running (AC-POP-007.1).
    onExpandedChanged: {
        if (!expanded) {
            return;
        }
        // While the service is restarting it reads brightness when it starts,
        // so no Refresh is needed.
        if (serviceClient.status === "ready" && popupMessage === "" && !serviceClient.connectPending) {
            serviceClient.call("Refresh", []);
        } else {
            serviceClient.reconnect();
        }
    }
}
