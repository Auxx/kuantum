/*
 * A slider with its label above it and its number at its end, used by every
 * slider in the popup (REQ-POP-002, REQ-POP-005).
 *
 * `value` is what the service reports; `null` disables the slider and hides
 * the number. While the slider is held it ignores `value`, and shows it
 * again on release (AC-POP-005.3). `begin()` comes before the first move of
 * a drag: on every press, and before the first keyboard or wheel change
 * after the slider gets keyboard focus or the pointer enters it
 * (AC-POP-002.3). `moved(level)` comes with each change the user makes.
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

    signal begin()
    signal moved(int level)

    readonly property bool known: value !== null && value !== undefined

    // A keyboard or wheel change already began a drag since focus or the
    // pointer came to the slider.
    property bool dragBegun: false
    // The current press already sent begin().
    property bool pressBegun: false

    // Shows the service's value again unless the slider is held.
    function sync() {
        if (!slider.pressed && known) {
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

    function startDrag() {
        dragBegun = true;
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

            onPressedChanged: {
                if (pressed) {
                    if (!root.pressBegun) {
                        root.pressBegun = true;
                        root.startDrag();
                    }
                } else {
                    root.pressBegun = false;
                    root.sync();
                }
            }

            onMoved: {
                if (pressed) {
                    if (!root.pressBegun) {
                        root.pressBegun = true;
                        root.startDrag();
                    }
                } else if (!root.dragBegun) {
                    root.startDrag();
                }
                root.moved(Math.round(value));
            }

            onActiveFocusChanged: {
                if (activeFocus) {
                    root.dragBegun = false;
                }
            }

            onHoveredChanged: {
                if (hovered && !pressed) {
                    root.dragBegun = false;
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
