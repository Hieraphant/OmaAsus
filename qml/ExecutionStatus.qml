pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."

ColumnLayout {
    id: root
    required property var session
    readonly property var run: session.execution
    property bool expanded: false
    Layout.fillWidth: true
    Layout.preferredWidth: 1
    spacing: 4
    RowLayout {
        Layout.fillWidth: true
        Note {
            objectName: "lastApply"
            text: root.run.summary
            font.pixelSize: 12
            color: root.run.busy || root.run.retryable ? Jade.amber : Jade.text
        }
        JadeButton {
            visible: root.run.details.length > 0
            objectName: "applyDetails"
            text: root.expanded ? "Hide" : "Details"
            implicitHeight: 26
            onClicked: root.expanded = !root.expanded
        }
        JadeButton {
            text: "Retry"
            objectName: "retry"
            enabled: root.run.retryable
            implicitHeight: 26
            onClicked: root.run.retry()
        }
    }
    Note {
        visible: root.expanded && root.run.details.length > 0
        text: root.run.details.join("\n")
        font.pixelSize: 12
    }
    RowLayout {
        visible: root.run.restart
        Note { text: "GPU Mode · Restart pending"; color: Jade.amber }
        JadeButton {
            objectName: "simulateRestart"
            text: "Simulate restart"
            enabled: !root.run.busy
            onClicked: root.run.simulateRestart()
        }
    }
}
