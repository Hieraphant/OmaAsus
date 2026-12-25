pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import "Readings.js" as R

Card {
    id: root
    required property var session
    readonly property var reading: session.readings["system.helper"]
    // Wait for the feed's next non-activating bus query. Display ticks alone
    // do not constitute a completed re-check.
    property real requested: -1
    readonly property real sampleTime: session.report.now - (reading?.age ?? -1)
    readonly property bool waiting: requested >= 0 && (!reading || sampleTime <= requested + 1)
    property bool guide: false
    title: "Hardware helper"
    RowLayout {
        Layout.fillWidth: true
        Metric { readings: root.session.readings; fieldKey: "system.helper"; label: "Connection" }
        JadeButton {
            text: root.waiting ? "Checking…" : "Re-check"
            objectName: "recheck"
            enabled: !root.waiting
            onClicked: { root.requested = root.session.report.now; root.session.refresh(5) }
        }
    }
    Note {
        text: root.waiting ? "Waiting for the next shared service check…"
            : (root.requested >= 0 ? "Re-checked  ·  " : "Checked  ·  ") + R.age(root.reading?.age)
    }
    Note {
        text: "Monitoring and local drafts are available. Hardware actions are inactive."
        color: Jade.amber
    }
    JadeButton {
        text: root.guide ? "Hide guide" : "Manual setup guide"
        onClicked: root.guide = !root.guide
    }
    Note {
        visible: root.guide
        text: "Run OmaAsus as your desktop user. Review the installation guide supplied with your build. " +
              "Check the helper files and bus policy below, then choose Re-check to observe the next connection result. " +
              "This build cannot install or start a helper."
    }
    Repeater {
        model: root.guide ? ["guide", "manual", "helper", "policy", "bus", "unit", "activation"] : []
        Note {
            required property string modelData
            readonly property var field: root.session.readings["system.files." + modelData]
            text: (field?.source ?? modelData) + "  ·  " + (field?.error || R.label(field))
        }
    }
    Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Jade.line }
    Note { text: "Profile automation"; color: Jade.text; font.weight: Font.DemiBold }
    Repeater {
        model: ["Apply once at startup","Reapply on resume or charger change"]
        RowLayout {
            id: automation
            required property string modelData
            Layout.fillWidth: true
            Note { text: automation.modelData }
            JadeButton { text: "Off"; enabled: false; implicitHeight: 28 }
        }
    }
    Note { text: "Manual OS power mode on Dashboard stays independent of app profiles." }
}
