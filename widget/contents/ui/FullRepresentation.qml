/*
 * The popup: a busy indicator until the service first answers, a message
 * while it can't show sliders (REQ-POP-007), otherwise the toolbar and,
 * in Simple mode, the All monitors slider.
 */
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
    Layout.preferredHeight: content.visible ? content.implicitHeight + Kirigami.Units.largeSpacing * 2 : Kirigami.Units.gridUnit * 12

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

    readonly property bool hasScreens: client.state !== null && (client.state.screens || []).length > 0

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

        Item {
            Layout.fillHeight: true
        }
    }
}
