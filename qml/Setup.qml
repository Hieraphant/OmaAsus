pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import "Readings.js" as R

Card {
    id: root
    required property var session
    readonly property var run: session.execution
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
        text: !root.run.enabled ? "Monitoring and local drafts only."
            : root.run.scenario === 1 ? "Simulated helper offline. Retry after recovery. OS mode remains separate."
            : "Simulated writes and readback only. No hardware access."
        color: Jade.amber
    }
    JadeButton {
        text: root.guide ? "Hide guide" : "Manual setup guide"
        onClicked: root.guide = !root.guide
    }
    Note {
        visible: root.guide
        text: "1. Run OmaAsus as your desktop user. Locate the guide and manual listed below.\n" +
              "2. For manual installation, follow the matching build’s guide outside OmaAsus. Check the helper binary, polkit rules, system bus policy, service unit and activation file.\n" +
              "3. Choose Re-check. Installed files do not establish a connection. Check the bus status separately.\n" +
              "This build cannot install, start or call a writer. Simulation shows sample statuses."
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
    Pick {
        objectName: "scenario"
        visible: root.run.enabled
        caption: "Simulated device conditions"
        model: root.run.scenarios
        currentIndex: root.run.scenario
        onActivated: i => root.run.scenario = i
    }
    Repeater {
        model: ["Apply once at startup","Reapply on resume or charger change"]
        RowLayout {
            id: automation
            required property string modelData
            Layout.fillWidth: true
            Note { text: automation.modelData }
            required property int index
            JadeButton {
                objectName: automation.index ? "reapply" : "startup"
                text: selected ? "On" : "Off"
                selected: automation.index ? root.run.automatic : root.run.startup
                enabled: root.run.enabled
                implicitHeight: 28
                onClicked: {
                    if (automation.index) root.run.automatic = !selected
                    else root.run.startup = !selected
                }
            }
        }
    }
    Note {
        visible: root.run.enabled && !root.session.book.path
        text: "Session only. Use --simulation-dir with a test directory to retain startup preferences and profiles."
    }
    RowLayout {
        visible: root.run.enabled
        enabled: root.run.automatic
        JadeButton { objectName: "resume"; text: "Simulate resume"; onClicked: root.run.eventTrigger(false) }
        JadeButton { objectName: "charger"; text: "Charger change"; onClicked: root.run.eventTrigger(true) }
    }
    Note { text: "Manual OS power mode on Quick Dashboard stays independent of app profiles." }
}
