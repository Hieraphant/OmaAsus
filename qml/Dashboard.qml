pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import "Readings.js" as Readings
import "Requests.js" as Req

ColumnLayout {
    id: root
    required property var session
    required property bool compact
    readonly property var reading: session.readings
    readonly property bool narrow: width < 725
    readonly property var lightMax: Req.fresh(reading["keyboard.max_brightness"])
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
            text: root.session.sourceName + " · " + root.session.rate + " Hz"
            font.pixelSize: 13
            color: Jade.muted
        }
    }

    GridLayout {
        columns: root.narrow ? 1 : 2
        columnSpacing: 16
        rowSpacing: 12
        Layout.fillWidth: true
        Card {
            Layout.fillHeight: true
            Layout.preferredWidth: 390
            Layout.minimumWidth: root.narrow ? 0 : 306
            title: "App profile"
            Choice {
                objectName: "profile"
                Layout.fillWidth: true
                labels: root.session.profiles.slice(0, 3)
                selection: root.session.profile
                onChosen: index => root.session.profile = index
            }
            Pick {
                visible: root.session.profiles.length > 3
                caption: "Active profile"
                model: root.session.profiles
                currentIndex: root.session.profile
                onActivated: i => root.session.profile = i
            }
            RowLayout {
                Layout.fillWidth: true
                Note { text: "Last apply  ·  None" }
                JadeButton { text: "Retry"; objectName: "retry"; enabled: false; implicitHeight: 27 }
            }
            Rectangle { color: Jade.line; Layout.fillWidth: true; implicitHeight: 1 }
            Note { text: "OS power mode  ·  Manual actions inactive" }
            Choice {
                objectName: "os-mode"
                Layout.fillWidth: true
                labels: ["Power saver", "Balanced", "Performance"]
                selection: -1
                enabled: false
            }
            RangeRow {
                objectName: "brightness"
                Layout.fillWidth: true
                label: "Brightness draft"
                low: 0; high: root.lightMax ?? 3
                valueLabel: current < 0 || root.lightMax === undefined ? "Unknown" : current + " / " + high
                current: root.session.brightness
                enabled: root.lightMax !== undefined
                onAdjusted: value => root.session.brightness = value
            }
        }
        History {
            objectName: "thermalHistory"
            session: root.session
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredWidth: 540
        }
    }
    GridLayout {
        columns: width < 482 ? 1 : 2
        columnSpacing: 14
        rowSpacing: 12
        Layout.fillWidth: true
        Repeater {
            model: [
                {title: "Processor", load: "cpu.load", clock: "cpu.fastest", fan: "fan.cpu.rpm", tint: Jade.mint},
                {title: "RX 7700S", load: "rx.busy", clock: "rx.sclk", fan: "fan.gpu.rpm", tint: Jade.amber}
            ]
            Rectangle {
                id: metric
                required property var modelData
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                Layout.fillHeight: true
                implicitHeight: activity.implicitHeight + 32
                radius: 10
                color: Jade.panel
                border.color: Jade.line
                ColumnLayout {
                    id: activity
                    width: parent.width - 32
                    x: 16
                    y: 16
                    spacing: 9
                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            text: metric.modelData.title
                            font.pixelSize: metric.width < 320 ? 14 : 16
                            elide: Text.ElideRight
                            font.weight: Font.DemiBold
                            Layout.fillWidth: true
                            color: Jade.text
                        }
                        Text {
                            objectName: "summary-" + metric.modelData.load
                            text: Readings.label(root.reading[metric.modelData.load])
                            color: metric.modelData.tint
                            font.pixelSize: 14
                            font.weight: Font.DemiBold
                        }
                    }
                    Trend {
                        objectName: "load-" + metric.modelData.load
                        samples: root.session.traces[metric.modelData.load] ?? []
                        tint: metric.modelData.tint
                    }
                    Text {
                        objectName: "summary-" + metric.modelData.clock
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: (metric.modelData.clock === "cpu.fastest" ? "Fastest core  " : "SCLK  ")
                              + Readings.label(root.reading[metric.modelData.clock])
                        color: Jade.muted
                        font.pixelSize: 13
                    }
                    Text {
                        objectName: "summary-" + metric.modelData.fan
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: (metric.modelData.fan === "fan.cpu.rpm" ? "CPU fan  " : "GPU fan  ")
                              + Readings.label(root.reading[metric.modelData.fan])
                        color: Jade.text
                        font.pixelSize: 14
                    }
                    Meter {
                        Layout.fillWidth: true
                        field: root.reading[metric.modelData.fan]
                        tint: metric.modelData.tint
                    }
                }
            }
        }
    }
    GridLayout {
        Layout.fillWidth: true
        columns: root.narrow ? 1 : 2
        columnSpacing: 16
        rowSpacing: 12
        Rectangle {
            radius: 10
            color: Jade.panel
            border.color: Jade.line
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            Layout.fillHeight: true
            implicitHeight: pairs.implicitHeight + 32
            ColumnLayout {
                id: pairs
                x: 16
                y: 16
                width: parent.width - 32
                spacing: 12
                Repeater {
                    model: [
                        ["CPU core", "apu.core.value", "Native package", "cpu.package"],
                        ["APU skin", "apu.skin_apu.value", "APU PPT", "apu.apu.value"],
                        ["dGPU skin", "apu.skin_dgpu.value", "RX draw", "rx.power"]
                    ]
                    RowLayout {
                        id: pair
                        required property var modelData
                        Layout.fillWidth: true
                        spacing: 10
                        Repeater {
                            model: [0, 2]
                            ColumnLayout {
                                id: datum
                                required property int modelData
                                readonly property string key: pair.modelData[modelData + 1]
                                Layout.fillWidth: true
                                Layout.preferredWidth: 1
                                spacing: 3
                                Text {
                                    text: pair.modelData[datum.modelData]
                                    color: Jade.muted
                                    font.pixelSize: 12
                                }
                                Text {
                                    objectName: "summary-" + datum.key
                                    text: Readings.label(root.reading[datum.key])
                                    color: root.reading[datum.key]?.stale ? Jade.amber : Jade.text
                                    font.pixelSize: 17
                                    Layout.fillWidth: true
                                    wrapMode: Text.Wrap
                                }
                            }
                        }
                    }
                }
                Text {
                    Layout.fillWidth: true
                    objectName: "summary-apu.stapm.limit"
                    text: "STAPM limit  " + Readings.label(root.reading["apu.stapm.limit"])
                    color: Jade.muted
                    font.pixelSize: 13
                    wrapMode: Text.Wrap
                }
                Note {
                    text: Readings.reportAge(root.session.report)
                    color: root.session.report.apuStale ? Jade.amber : Jade.muted
                }
            }
        }
        History {
            objectName: "fastHistory"
            session: root.session
            power: true
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            Layout.fillHeight: true
        }
    }
    Sections {
        Layout.fillWidth: true
        page: 0
        compact: root.compact
        session: root.session
        summaryKeys: [
            "cpu.tctl", "igpu.edge", "rx.edge", "cpu.load", "cpu.fastest", "rx.busy", "rx.sclk",
            "fan.cpu.rpm", "fan.gpu.rpm", "apu.core.value", "cpu.package", "apu.skin_apu.value",
            "apu.apu.value", "apu.skin_dgpu.value", "rx.power", "apu.stapm.limit", "apu.fast.value"
        ]
    }
}
