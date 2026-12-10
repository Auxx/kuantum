/*
 * The popup: a busy indicator until the service first answers, a message
 * while it can't show sliders (REQ-POP-007), otherwise the toolbar and,
 * in Simple mode, the All monitors slider, in Advanced mode one row per
 * screen in a list that scrolls once the popup is as high as it gets
 * (REQ-POP-003, AC-POP-005.5).
 */
pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.extras as PlasmaExtras
import org.kde.plasma.plasmoid
import org.kde.kirigami as Kirigami

PlasmaExtras.Representation {
    id: popup

    required property ServiceClient client
    // The widget's version, from its metadata (AC-POP-007.2).
    required property string widgetVersion

    Layout.minimumWidth: Kirigami.Units.gridUnit * 18
    Layout.minimumHeight: Kirigami.Units.gridUnit * 8
    Layout.preferredWidth: Kirigami.Units.gridUnit * 20
    Layout.maximumHeight: Kirigami.Units.gridUnit * 24
    Layout.preferredHeight: content.visible ? Math.min(content.implicitHeight + Kirigami.Units.largeSpacing * 2, Layout.maximumHeight) : Kirigami.Units.gridUnit * 12

    PlasmaComponents.BusyIndicator {
        anchors.centerIn: parent
        visible: popup.client.status === "connecting"
        running: visible
    }

    StatusMessage {
        anchors.centerIn: parent
        width: parent.width - Kirigami.Units.largeSpacing * 4
        visible: popup.client.status === "notRunning"
        text: i18n("Kuantum's service isn't running")
        explanation: i18n("Its log may say why: %1", "journalctl --user -t kuantum")
    }

    StatusMessage {
        anchors.centerIn: parent
        width: parent.width - Kirigami.Units.largeSpacing * 4
        visible: popup.client.status === "mismatch"
        text: i18n("Kuantum's widget and service don't match")
        explanation: i18n("Widget %1, service %2. Log out and back in, or reinstall Kuantum.", popup.widgetVersion, popup.client.serviceVersion !== "" ? popup.client.serviceVersion : i18n("unknown"))
    }

    readonly property var screens: client.state !== null ? (client.state.screens || []) : []
    readonly property bool hasScreens: screens.length > 0

    // Expanded screens are kept by output name, also while unplugged, so a
    // screen comes back expanded (AC-POP-004.5).
    function isExpanded(output) {
        return Array.from(Plasmoid.configuration.expanded).indexOf(output) !== -1;
    }

    function toggleExpanded(output) {
        const list = Array.from(Plasmoid.configuration.expanded);
        const at = list.indexOf(output);
        if (at === -1) {
            list.push(output);
        } else {
            list.splice(at, 1);
        }
        Plasmoid.configuration.expanded = list;
    }

    ColumnLayout {
        id: content

        anchors.fill: parent
        anchors.margins: Kirigami.Units.largeSpacing
        visible: popup.client.status === "ready"

        Toolbar {
            Layout.fillWidth: true
            advanced: Plasmoid.configuration.advanced
            onAdvancedToggled: on => Plasmoid.configuration.advanced = on
            onSettingsClicked: Plasmoid.internalAction("configure").trigger()
        }

        PlasmaExtras.PlaceholderMessage {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignCenter
            visible: popup.client.state !== null && !popup.hasScreens
            text: i18n("No screens found")
        }

        AllMonitorsRow {
            Layout.fillWidth: true
            visible: popup.hasScreens && !Plasmoid.configuration.advanced
            client: popup.client
        }

        PlasmaComponents.ScrollView {
            id: scroll

            Layout.fillWidth: true
            Layout.fillHeight: true
            // As high as the rows, less when the popup reaches its maximum
            // height; the toolbar stays in place.
            Layout.preferredHeight: rows.implicitHeight
            Layout.maximumHeight: rows.implicitHeight
            Layout.minimumHeight: Math.min(rows.implicitHeight, Kirigami.Units.gridUnit * 3)
            visible: popup.hasScreens && Plasmoid.configuration.advanced
            contentWidth: availableWidth

            ColumnLayout {
                id: rows

                width: scroll.availableWidth
                spacing: Kirigami.Units.largeSpacing

                // A number, not the screens: a StateChanged that keeps the
                // count keeps the rows, so a held slider isn't destroyed
                // under the pointer (AC-POP-005.3).
                Repeater {
                    model: popup.screens.length

                    ScreenRow {
                        required property int index

                        Layout.fillWidth: true
                        client: popup.client
                        screen: popup.screens[index] || null
                        expanded: screen !== null && popup.isExpanded(screen.output)
                        onToggleExpanded: popup.toggleExpanded(screen.output)
                    }
                }
            }
        }

        Item {
            Layout.fillHeight: true
        }
    }
}
