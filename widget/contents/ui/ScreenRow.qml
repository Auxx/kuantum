/*
 * Advanced mode: one screen's row (REQ-POP-003). Its first line has the
 * screen name, the tag and the Expand button; under it, while the screen
 * isn't responding, the warning (AC-POP-007.5), while it is detecting, the
 * note of AC-POP-007.4, then the main slider, or, while the screen is
 * expanded, the expanded view (REQ-POP-004). The popup keeps which screens
 * are expanded, by output name (AC-POP-004.5).
 */
pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import org.kde.plasma.components as PlasmaComponents
import org.kde.kirigami as Kirigami

ColumnLayout {
    id: row

    required property ServiceClient client
    // The screen's entry of the state document's `screens`.
    property var screen: null
    property bool expanded: false

    signal toggleExpanded()

    readonly property string screenName: screen !== null ? screen.name : ""
    readonly property bool detecting: screen !== null && screen.detecting
    readonly property bool hasWarning: screen !== null && screen.warning !== null && screen.warning !== undefined

    // The tag for the screen's kind; none while it is detecting (AC-POP-003.3).
    readonly property string tag: {
        if (screen === null || detecting) {
            return "";
        }
        switch (screen.kind) {
        case "ddcci":
            return i18nc("tag: the main slider drives DDC/CI brightness", "DDC/CI");
        case "backlight":
            return i18nc("tag: the main slider drives the backlight", "Backlight");
        case "software":
            return i18nc("tag: the main slider drives software brightness", "Software");
        }
        return "";
    }

    spacing: Kirigami.Units.smallSpacing

    RowLayout {
        Layout.fillWidth: true
        spacing: Kirigami.Units.smallSpacing

        PlasmaComponents.Label {
            Layout.fillWidth: true
            text: row.screenName
            elide: Text.ElideRight
        }

        PlasmaComponents.Label {
            visible: row.tag !== ""
            text: row.tag
            font: Kirigami.Theme.smallFont
            opacity: 0.7
        }

        PlasmaComponents.ToolButton {
            readonly property string verb: row.expanded ? i18n("Collapse") : i18n("Expand")

            icon.name: row.expanded ? "arrow-up" : "arrow-down"
            text: verb
            display: PlasmaComponents.AbstractButton.IconOnly
            Accessible.name: row.expanded ? i18nc("accessible name of a screen's Collapse button", "Collapse %1", row.screenName) : i18nc("accessible name of a screen's Expand button", "Expand %1", row.screenName)
            PlasmaComponents.ToolTip.text: verb
            PlasmaComponents.ToolTip.visible: hovered
            PlasmaComponents.ToolTip.delay: 1000
            onClicked: row.toggleExpanded()
        }
    }

    // On its own line, so the name stays readable (AC-POP-007.5).
    RowLayout {
        Layout.fillWidth: true
        visible: row.hasWarning
        spacing: Kirigami.Units.smallSpacing

        Kirigami.Icon {
            Layout.preferredWidth: Kirigami.Units.iconSizes.small
            Layout.preferredHeight: Kirigami.Units.iconSizes.small
            source: "dialog-warning"
        }

        PlasmaComponents.Label {
            Layout.fillWidth: true
            text: i18n("Not responding over DDC/CI")
            wrapMode: Text.Wrap
        }
    }

    PlasmaComponents.Label {
        Layout.fillWidth: true
        visible: row.detecting
        text: i18n("Looking for DDC/CI…")
        font: Kirigami.Theme.smallFont
        opacity: 0.7
        wrapMode: Text.Wrap
    }

    LevelSlider {
        id: mainSlider

        Layout.fillWidth: true
        visible: !row.expanded
        accessibleName: i18nc("accessible name of a screen's main slider", "%1, brightness", row.screenName)
        value: row.screen !== null && !row.detecting ? row.screen.level : null
        onMoved: level => row.client.call("SetLevel", [row.screen.output, level])
    }

    Loader {
        Layout.fillWidth: true
        active: row.expanded && row.screen !== null
        visible: active

        sourceComponent: ExpandedScreen {
            client: row.client
            screen: row.screen
            screenName: row.screenName
        }
    }

    // A StateChanged whose level is unchanged still puts back a slider the
    // keyboard moved where the service didn't follow.
    Connections {
        target: row.client

        function onStateChanged() {
            mainSlider.sync();
        }
    }
}
