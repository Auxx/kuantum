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
    toolTipMainText: Plasmoid.title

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

    // Opening the popup calls the service again if it wasn't running
    // (AC-POP-007.1).
    onExpandedChanged: {
        if (expanded) {
            serviceClient.reconnect();
        }
    }
}
