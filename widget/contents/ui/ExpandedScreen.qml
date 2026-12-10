/*
 * One screen's expanded view (REQ-POP-004): every control the screen has,
 * in place of its main slider. The main slider, labelled by what it drives;
 * on a DDC/CI screen, software brightness in percent with its note while
 * Plasma applies it over DDC/CI; while HDR is on, HDR peak and normal
 * brightness in nits, sent on release; when the screen has HDR, the HDR
 * checkbox. A refused request shows its message under its control for
 * 5 seconds, and the control shows what the document says again
 * (AC-POP-005.6).
 */
pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import org.kde.plasma.components as PlasmaComponents
import org.kde.kirigami as Kirigami

ColumnLayout {
    id: view

    required property ServiceClient client
    // The screen's entry of the state document's `screens`.
    required property var screen
    required property string screenName

    readonly property string output: screen.output
    readonly property bool detecting: screen.detecting
    readonly property var software: screen.software
    readonly property var hdr: screen.hdr
    readonly property bool hdrSupported: hdr !== null && hdr.supported === true
    readonly property bool hdrOn: hdrSupported && hdr.on === true

    // The request whose refusal shows, and its message.
    property string errorMethod: ""
    property string errorText: ""
    // The HDR state just asked for, shown until the service reports one;
    // null when nothing is on its way.
    property var pendingHdr: null

    readonly property string mainLabel: {
        switch (screen.kind) {
        case "ddcci":
            return i18n("DDC/CI brightness");
        case "backlight":
            return i18n("Backlight");
        }
        return i18n("Software brightness");
    }

    function accessible(label) {
        return i18nc("accessible name of a slider: screen name, slider label", "%1, %2", screenName, label);
    }

    function syncSliders() {
        mainSlider.sync();
        softwareSlider.sync();
        peakSlider.sync();
        normalSlider.sync();
    }

    onHdrOnChanged: pendingHdr = null

    spacing: Kirigami.Units.smallSpacing

    LevelSlider {
        id: mainSlider

        Layout.fillWidth: true
        label: view.mainLabel
        accessibleName: view.accessible(view.mainLabel)
        value: view.detecting ? null : view.screen.level
        onMoved: level => view.client.call("SetLevel", [view.output, level])
    }

    ErrorNote {
        method: "SetLevel"
    }

    LevelSlider {
        id: softwareSlider

        readonly property string labelText: i18n("Software brightness")

        Layout.fillWidth: true
        visible: view.screen.kind === "ddcci" && view.software !== null
        label: labelText
        accessibleName: view.accessible(labelText)
        unit: "%"
        value: view.software !== null ? view.software.percent : null
        onMoved: percent => view.client.call("SetSoftwareBrightness", [view.output, percent])
    }

    PlasmaComponents.Label {
        Layout.fillWidth: true
        visible: softwareSlider.visible && view.software.viaDdcCi === true
        text: i18n("Plasma applies this over DDC/CI")
        font: Kirigami.Theme.smallFont
        opacity: 0.7
        wrapMode: Text.Wrap
    }

    ErrorNote {
        method: "SetSoftwareBrightness"
    }

    LevelSlider {
        id: peakSlider

        readonly property string labelText: i18n("HDR peak brightness")

        Layout.fillWidth: true
        visible: view.hdrOn
        label: labelText
        accessibleName: view.accessible(labelText)
        unit: "nits"
        sendOnRelease: true
        from: view.hdrOn ? view.hdr.peakRange[0] : 0
        to: view.hdrOn ? view.hdr.peakRange[1] : 100
        // A wheel notch or arrow key moves 1 nit, so Plasma's own values
        // (203) can be set again; a drag snaps to the document's step.
        stepSize: 1
        dragStep: view.hdrOn ? view.hdr.step : 0
        value: view.hdrOn ? view.hdr.peak : null
        onMoved: nits => view.client.call("SetHdrPeak", [view.output, nits])
    }

    ErrorNote {
        method: "SetHdrPeak"
    }

    LevelSlider {
        id: normalSlider

        readonly property string labelText: i18n("HDR normal brightness")

        Layout.fillWidth: true
        visible: view.hdrOn
        label: labelText
        accessibleName: view.accessible(labelText)
        unit: "nits"
        sendOnRelease: true
        from: view.hdrOn ? view.hdr.normalRange[0] : 0
        to: view.hdrOn ? view.hdr.normalRange[1] : 100
        // A wheel notch or arrow key moves 1 nit, so Plasma's own values
        // (203) can be set again; a drag snaps to the document's step.
        stepSize: 1
        dragStep: view.hdrOn ? view.hdr.step : 0
        value: view.hdrOn ? view.hdr.normal : null
        onMoved: nits => view.client.call("SetHdrNormal", [view.output, nits])
    }

    ErrorNote {
        method: "SetHdrNormal"
    }

    PlasmaComponents.CheckBox {
        visible: view.hdrSupported
        text: i18n("HDR")
        Accessible.name: i18nc("accessible name of a screen's HDR checkbox", "%1, HDR", view.screenName)
        // Clicking asks the service; the box shows what it reports
        // (AC-POP-004.4).
        checkable: false
        checked: view.pendingHdr !== null ? view.pendingHdr : view.hdrOn
        onClicked: {
            const on = !checked;
            view.pendingHdr = on;
            pendingTimer.restart();
            view.client.call("SetHdr", [view.output, on]);
        }
    }

    ErrorNote {
        method: "SetHdr"
    }

    // Shows the service again if it never reported the HDR state asked for.
    Timer {
        id: pendingTimer

        interval: 5000
        onTriggered: view.pendingHdr = null
    }

    Timer {
        id: errorTimer

        interval: 5000
        onTriggered: view.errorMethod = ""
    }

    component ErrorNote: PlasmaComponents.Label {
        required property string method

        Layout.fillWidth: true
        visible: view.errorMethod === method
        text: view.errorText
        color: Kirigami.Theme.negativeTextColor
        font: Kirigami.Theme.smallFont
        wrapMode: Text.Wrap
    }

    Connections {
        target: view.client

        // A StateChanged whose value is unchanged still puts back a slider
        // the keyboard moved where the service didn't follow.
        function onStateChanged() {
            view.syncSliders();
        }

        function onCallFailed(method, args, message) {
            if (args.length === 0 || args[0] !== view.output) {
                return;
            }
            if (method === "SetHdr") {
                view.pendingHdr = null;
            }
            view.errorMethod = method;
            view.errorText = message;
            errorTimer.restart();
            view.syncSliders();
        }
    }
}
