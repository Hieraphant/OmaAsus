pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."

ColumnLayout {
    id: root
    required property var session
    readonly property var reading: session.sample
    readonly property bool narrow: width < 645
    spacing: narrow ? 12 : 18
    RowLayout {
        Layout.fillWidth: true
        Text {
            text: "Dashboard"
            font.pixelSize: root.narrow ? 21 : 26
            font.weight: Font.DemiBold
            color: Jade.text
            Layout.fillWidth: true
        }
        Text {
            objectName: "streamRate"
            text: "Simulated · " + root.session.rate + " Hz"
            font.pixelSize: 13
            color: Jade.muted
        }
    }

    GridLayout {
        columns: root.narrow ? 1 : 2
        columnSpacing: 16
        rowSpacing: 12
        Layout.fillWidth: true
        History {
            objectName: "thermalHistory"
            session: root.session
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredWidth: 540
        }
        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredWidth: 376
            Layout.minimumWidth: root.narrow ? 0 : 312
            implicitHeight: controls.implicitHeight + 36
            color: Jade.panel
            border.color: Jade.line
            radius: 10
            ColumnLayout {
                id: controls
                anchors.fill: parent
                anchors.margins: 17
                spacing: 12
                Text {
                    text: "App profile"
                    color: Jade.text
                    font.pixelSize: 15
                    font.weight: Font.DemiBold
                }
                Choice {
                    objectName: "profile"
                    Layout.fillWidth: true
                    labels: root.session.profiles
                    selection: root.session.profile
                    onChosen: index => root.session.profile = index
                }
                Text {
                    text: "Session only. No hardware requests."
                    color: Jade.muted
                    font.pixelSize: 12
                }
                Rectangle { color: Jade.line; Layout.fillWidth: true; height: 1 }
                RangeRow {
                    objectName: "brightness"
                    Layout.fillWidth: true
                    label: "Keyboard brightness"
                    low: 0; high: 3; unit: " / 3"
                    current: root.session.brightness
                    onAdjusted: value => root.session.brightness = value
                }
            }
        }
    }
    GridLayout {
        columns: root.narrow ? 1 : 2
        columnSpacing: 16
        rowSpacing: 12
        Layout.fillWidth: true
        Repeater {
            model: ["Processor", "RX 7700S"]
            Rectangle {
                id: metric
                required property string modelData
                required property int index
                readonly property bool cpu: index === 0
                readonly property int load: cpu ? root.reading.cpuLoad : root.reading.rxLoad
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                implicitHeight: 146
                radius: 10
                color: Jade.panel
                border.color: Jade.line
                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 17
                    RowLayout {
                        Text {
                            text: metric.modelData
                            font.pixelSize: 16
                            font.weight: Font.DemiBold
                            Layout.fillWidth: true
                            color: Jade.text
                        }
                        Text {
                            text: metric.load + "% load"
                            color: metric.cpu ? Jade.mint : Jade.amber
                            font.pixelSize: 14
                            font.weight: Font.DemiBold
                        }
                    }
                    Rectangle {
                        Layout.fillWidth: true
                        height: 5
                        radius: 3
                        color: Jade.line
                        Rectangle {
                            width: parent.width * metric.load / 100
                            height: 5
                            radius: 3
                            color: metric.cpu ? Jade.mint : Jade.amber
                        }
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        Repeater {
                            model: metric.cpu ? ["APU package", "CPU fan"] : ["RX draw", "GPU fan"]
                            Column {
                                id: datum
                                required property string modelData
                                required property int index
                                Layout.fillWidth: true
                                Layout.preferredWidth: 1
                                spacing: 4
                                Text { text: datum.modelData; font.pixelSize: 12; color: Jade.muted }
                                Text {
                                    font.pixelSize: 18
                                    color: Jade.text
                                    text: datum.index === 0 ? (metric.cpu ? root.reading.packageW : root.reading.rxW) + " W"
                                                      : (metric.cpu ? root.reading.cpuRpm : root.reading.gpuRpm) + " RPM"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
