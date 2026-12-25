pragma ComponentBehavior: Bound
import QtQuick
import OmaAsus 1.0
import QtQuick.Layouts
import "."
import "Readings.js" as Readings

Rectangle {
    id: root
    required property var session
    property bool compact: false
    readonly property bool tight: width < 460
    readonly property bool mini: power && width < 154
    property bool processor: false
    property bool power: false
    readonly property var channels: {
        if (power) return [{key: "apu.fast.value", label: "PPT fast · RyzenAdj", tint: Jade.blue}]
        const cpu = {key: "cpu.tctl", label: "CPU Tctl", tint: Jade.mint}
        return processor ? [cpu] : [
            cpu,
            {key: "igpu.edge", label: "Radeon 680M", tint: Jade.blue},
            {key: "rx.edge", label: "RX 7700S", tint: Jade.amber}
        ]
    }
    readonly property real axisLow: plot.low
    readonly property real axisHigh: plot.high
    implicitHeight: compact ? 142 : processor ? 185 : power ? 144 : 192
    radius: 10
    color: Jade.panel
    border.color: Jade.line
    ColumnLayout {
        anchors.fill: parent
        anchors.margins: root.compact ? 9 : 14
        spacing: root.compact ? 4 : 8
        Row {
            Layout.fillWidth: true
            spacing: 0
            Repeater {
                model: root.channels
                ColumnLayout {
                    id: seriesLabel
                    required property var modelData
                    width: parent.width / root.channels.length
                    spacing: 5
                    Row {
                        spacing: 6
                        Rectangle {
                            width: 7; height: 7; radius: 4
                            anchors.verticalCenter: parent.verticalCenter
                            color: seriesLabel.modelData.tint
                        }
                        Text {
                            objectName: "legend-" + seriesLabel.modelData.key
                            text: root.mini ? "PPT fast" : seriesLabel.modelData.label
                            font.pixelSize: root.tight ? 11 : 13
                            color: Jade.muted
                        }
                    }
                    Text {
                        objectName: "plot-" + seriesLabel.modelData.key
                        text: Readings.label(root.session.overview[seriesLabel.modelData.key])
                        Layout.fillWidth: true
                        minimumPixelSize: 10
                        fontSizeMode: Text.HorizontalFit
                        font.pixelSize: root.compact ? 17 : root.tight ? 21 : 25
                        font.weight: Font.DemiBold
                        color: seriesLabel.modelData.tint
                    }
                }
            }
        }
        Note {
            text: root.channels.map(c => {
                const issue = Readings.problem(root.session.overview[c.key])
                return issue ? c.label + " · " + issue : ""
            }).filter(Boolean).join("  ")
            visible: text.length > 0
            color: Jade.amber
            font.pixelSize: 11
        }
        HistoryPlot {
            id: plot
            objectName: "historyPlot"
            session: root.session
            keys: root.channels.map(c => c.key)
            colors: root.channels.map(c => c.tint)
            Layout.fillWidth: true
            Layout.fillHeight: true
        }
    }
}
