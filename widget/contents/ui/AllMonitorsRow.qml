/*
 * Simple mode: the All monitors slider (REQ-POP-002). The service works out
 * the level it shows and what a drag does (REQ-MON-005); the slider only
 * sends BeginAllDrag and SetAllLevel.
 */
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: row

    required property ServiceClient client

    LevelSlider {
        id: allSlider

        Layout.fillWidth: true
        iconName: "brightness-high"
        label: i18n("All monitors")
        value: row.client.state !== null ? row.client.state.allLevel : null
        onBegin: row.client.call("BeginAllDrag")
        onMoved: level => row.client.call("SetAllLevel", [level])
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
