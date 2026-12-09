import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import org.kde.kcmutils as KCM
import org.kde.plasma.workspace.dbus as DBus

// A page that saves through D-Bus, with no cfg_ property.
KCM.SimpleKCM {
    Kirigami.FormLayout {
        QQC2.Switch {
            id: flag
            Kirigami.FormData.label: "Flag on the service:"
            onToggled: DBus.SessionBus.asyncCall({
                "service": "org.hexmode.KuantumSpike",
                "path": "/org/hexmode/KuantumSpike",
                "iface": "org.hexmode.KuantumSpike",
                "member": "SetFlag",
                "arguments": [checked],
                "signature": "(b)", // the whole argument list, as a struct
            }, (reply) => status.text = "SetFlag(" + checked + ") ok",
               (reply) => status.text = "SetFlag failed: " + reply.error.name + ": " + reply.error.message)
        }
        QQC2.Label { id: status; text: "not called yet" }
    }
}
