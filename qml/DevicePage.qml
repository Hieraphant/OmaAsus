import QtQuick
import QtQuick.Layouts
import "."
import "Readings.js" as Readings

// The four device editors are intentionally still empty. They share this
// read-only preview so moving between the two windows can be tested.
ColumnLayout {
    id: root
    required property int page
    required property var session
    readonly property var dataPoint: session.sample
    readonly property var preview: [
        "", "CPU Tctl     " + Readings.label(dataPoint, "cpu", " °C"),
        "680M     " + Readings.label(dataPoint, "igpu", " °C") + "       RX 7700S     " + Readings.label(dataPoint, "dgpu", " °C"),
        "CPU     " + Readings.label(dataPoint, "cpuRpm", " RPM") + "       GPU     " + Readings.label(dataPoint, "gpuRpm", " RPM"),
        "Keyboard brightness     " + session.brightness + " / 3", ""
    ]
    spacing: 18
    Text {
        color: Jade.text
        font.pixelSize: 24
        font.weight: Font.DemiBold
        text: Jade.names[root.page]
    }
    Rectangle {
        Layout.fillWidth: true
        implicitHeight: details.implicitHeight + 46
        color: Jade.panel
        border.color: Jade.line
        radius: 10
        ColumnLayout {
            id: details
            anchors.centerIn: parent
            width: parent.width - 40
            spacing: 16
            Text {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                objectName: "preview"
                text: root.preview[root.page]
                font.weight: Font.DemiBold
                font.pixelSize: 17
                color: Jade.mint
            }
            Text {
                objectName: "refreshError"
                text: root.dataPoint.error
                visible: text.length > 0
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                color: Jade.amber
            }
            Text {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                text: "Simulated reading. Device controls are outside this harness."
                color: Jade.muted
                font.pixelSize: 13
            }
        }
    }
}
