/*
 * Kuantum's toolbar: the Advanced switch (REQ-POP-001). It shows `advanced`
 * and reports the user's changes; the popup saves them. The Configure
 * Kuantum window opens from the Configure button Plasma puts in the system
 * tray's header, so the toolbar has no button of its own for it.
 */
import QtQuick
import QtQuick.Layouts
import org.kde.plasma.components as PlasmaComponents

RowLayout {
    id: toolbar

    property bool advanced: false

    signal advancedToggled(bool on)

    PlasmaComponents.Switch {
        text: i18n("Advanced")
        checked: toolbar.advanced
        onToggled: toolbar.advancedToggled(checked)
    }

    Item {
        Layout.fillWidth: true
    }
}
