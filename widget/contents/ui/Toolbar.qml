/*
 * Kuantum's toolbar: the Advanced switch and the Settings button
 * (REQ-POP-001). It shows `advanced` and reports the user's changes; the
 * popup saves them and opens the Configure Kuantum window.
 */
import QtQuick
import QtQuick.Layouts
import org.kde.plasma.components as PlasmaComponents

RowLayout {
    id: toolbar

    property bool advanced: false

    signal advancedToggled(bool on)
    signal settingsClicked()

    PlasmaComponents.Switch {
        text: i18n("Advanced")
        checked: toolbar.advanced
        onToggled: toolbar.advancedToggled(checked)
    }

    Item {
        Layout.fillWidth: true
    }

    PlasmaComponents.ToolButton {
        icon.name: "configure"
        text: i18n("Settings")
        display: PlasmaComponents.AbstractButton.IconOnly
        Accessible.name: text
        PlasmaComponents.ToolTip.text: text
        PlasmaComponents.ToolTip.visible: hovered
        PlasmaComponents.ToolTip.delay: 1000
        onClicked: toolbar.settingsClicked()
    }
}
