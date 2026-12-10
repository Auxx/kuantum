/*
 * Simple mode: the All monitors slider (REQ-POP-002). The service works out
 * the level it shows and what a drag does (REQ-MON-005); the slider only
 * sends BeginAllDrag and SetAllLevel. Under it: a note while any screen is
 * detecting, and a line per screen that isn't responding (AC-POP-007.4, .5).
 */
pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import org.kde.plasma.components as PlasmaComponents
import org.kde.kirigami as Kirigami

ColumnLayout {
    id: row

    required property ServiceClient client

    readonly property var screens: client.state !== null ? (client.state.screens || []) : []
    readonly property var warned: screens.filter(screen => screen.warning !== null && screen.warning !== undefined)

    spacing: Kirigami.Units.smallSpacing

    LevelSlider {
        id: allSlider

        Layout.fillWidth: true
        iconName: "brightness-high"
        label: i18n("All monitors")
        value: row.client.state !== null ? row.client.state.allLevel : null
        onBegin: row.client.call("BeginAllDrag")
        onMoved: level => row.client.call("SetAllLevel", [level])
    }

    PlasmaComponents.Label {
        Layout.fillWidth: true
        visible: row.screens.some(screen => screen.detecting)
        text: i18n("Looking for DDC/CI…")
        font: Kirigami.Theme.smallFont
        opacity: 0.7
        wrapMode: Text.Wrap
    }

    Repeater {
        model: row.warned

        RowLayout {
            id: warning

            required property var modelData

            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing

            Kirigami.Icon {
                Layout.preferredWidth: Kirigami.Units.iconSizes.small
                Layout.preferredHeight: Kirigami.Units.iconSizes.small
                source: "dialog-warning"
            }

            PlasmaComponents.Label {
                Layout.fillWidth: true
                text: i18nc("%1 is a screen name", "%1: Not responding over DDC/CI", warning.modelData.name)
                wrapMode: Text.Wrap
            }
        }
    }

    // A StateChanged whose allLevel is unchanged still puts back a slider the
    // keyboard moved where the service didn't follow (AC-POP-002.4).
    Connections {
        target: row.client

        function onStateChanged() {
            allSlider.sync();
        }
    }
}
