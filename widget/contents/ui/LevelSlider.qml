/*
 * A slider with its label above it and its number at its end, used by every
 * slider in the popup (REQ-POP-002, REQ-POP-005).
 *
 * `value` is what the service reports; `null` disables the slider and hides
 * the number. While the slider is held it ignores `value`, and shows it
 * again on release (AC-POP-005.3). `begin()` comes before the first move of
 * a drag: on every press (Qt counts an arrow key as a press too), and before
 * every wheel change, so a notch after a drag, or after the service changed
 * the levels, starts from the levels the screens have (AC-POP-002.3,
 * AC-POP-005.4). `moved(level)` comes with each change of the level the
 * user makes; a wheel change that doesn't reach the next level sends
 * nothing. With `sendOnRelease`, a drag sends one `moved()` on release, for
 * values Plasma takes uncoalesced (AC-POP-005.1); a wheel notch sends at
 * once, an arrow key when it is released. A wheel notch or arrow key moves
 * by `stepSize`; a drag snaps to `dragStep`, when it is larger
 * (AC-POP-004.2).
 */
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.plasma.components as PlasmaComponents
import org.kde.kirigami as Kirigami

ColumnLayout {
    id: root

    // The text above the slider; none when empty.
    property string label: ""
    // An icon before the label; none when empty.
    property string iconName: ""
    property string accessibleName: label
    // The service's value, or null while it isn't known.
    property var value: null
    // How the number is shown: "" a bare level, "%" a percent, "nits".
    property string unit: ""
    property int from: 0
    property int to: 100
    property int stepSize: 1
    // What a drag snaps to; 0 for stepSize.
    property int dragStep: 0
    property bool sendOnRelease: false

    signal begin()
    signal moved(int level)

    readonly property bool known: value !== null && value !== undefined

    // The current press already sent begin().
    property bool pressBegun: false
    // The level of the last moved(); a change to the same level isn't sent.
    property int lastSent: -1
    // An arrow key is held: Qt reports it as a press, which isn't a drag.
    property bool keyDown: false
    // With sendOnRelease, the level the held slider will send on release;
    // -1 for none.
    property int pendingLevel: -1

    // Shows the service's value again unless the slider is held.
    function sync() {
        // Not `known`: in onValueChanged its binding may not have caught up.
        if (!slider.pressed && value !== null && value !== undefined) {
            slider.value = value;
        }
    }

    function format(number) {
        if (unit === "%") {
            return i18nc("a percent next to a slider", "%1%", number);
        }
        if (unit === "nits") {
            return i18nc("nits next to a slider", "%1 nits", number);
        }
        return String(number);
    }

    // `level` on the drag step, counted from `from`; `to` stays reachable.
    function snap(level) {
        if (dragStep <= stepSize) {
            return level;
        }
        const snapped = from + Math.round((level - from) / dragStep) * dragStep;
        return Math.min(Math.max(snapped, from), to);
    }

    function startDrag() {
        lastSent = -1;
        begin();
    }

    onValueChanged: sync()
    Component.onCompleted: sync()

    spacing: Kirigami.Units.smallSpacing

    RowLayout {
        Layout.fillWidth: true
        visible: root.label !== ""
        spacing: Kirigami.Units.smallSpacing

        Kirigami.Icon {
            Layout.preferredWidth: Kirigami.Units.iconSizes.small
            Layout.preferredHeight: Kirigami.Units.iconSizes.small
            visible: root.iconName !== ""
            source: root.iconName
        }

        PlasmaComponents.Label {
            Layout.fillWidth: true
            text: root.label
            elide: Text.ElideRight
        }
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: Kirigami.Units.smallSpacing

        PlasmaComponents.Slider {
            id: slider

            Layout.fillWidth: true
            from: root.from
            to: root.to
            stepSize: root.stepSize
            snapMode: QQC2.Slider.SnapAlways
            wheelEnabled: true
            enabled: root.known
            Accessible.name: root.accessibleName

            // A value set while the old range held it in was clamped
            // (AC-POP-004.3); the slider's own range has changed by now.
            onFromChanged: root.sync()
            onToChanged: root.sync()

            Keys.onPressed: event => {
                root.keyDown = true;
                event.accepted = false;
            }
            Keys.onReleased: event => {
                root.keyDown = false;
                event.accepted = false;
            }

            onPressedChanged: {
                if (pressed) {
                    if (!root.pressBegun) {
                        root.pressBegun = true;
                        root.startDrag();
                    }
                } else {
                    root.pressBegun = false;
                    const level = root.pendingLevel;
                    root.pendingLevel = -1;
                    if (level !== -1 && !(root.known && level === root.value)) {
                        // Shows the value sent until the service reports it.
                        root.lastSent = level;
                        root.moved(level);
                        return;
                    }
                    root.sync();
                }
            }

            onMoved: {
                let level = Math.round(value);
                if (pressed && !root.keyDown && root.dragStep > root.stepSize) {
                    level = root.snap(level);
                    value = level;
                }
                if (pressed) {
                    if (!root.pressBegun) {
                        root.pressBegun = true;
                        root.startDrag();
                    }
                } else {
                    // The wheel: a touchpad moves in fractions of a step.
                    if (root.known && level === root.value) {
                        return;
                    }
                    root.startDrag();
                }
                if (pressed && root.sendOnRelease) {
                    root.pendingLevel = level;
                    return;
                }
                if (level !== root.lastSent) {
                    root.lastSent = level;
                    root.moved(level);
                }
            }
        }

        PlasmaComponents.Label {
            // Wide enough for the longest number, so the slider doesn't move.
            Layout.minimumWidth: widest.width
            horizontalAlignment: Text.AlignRight
            text: root.known ? root.format(Math.round(slider.value)) : ""

            TextMetrics {
                id: widest

                text: root.format(root.to)
            }
        }
    }
}
