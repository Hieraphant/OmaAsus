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
    property alias detailsOpen: status.expanded
    property alias sourcesOpen: sensors.sources
    readonly property var reading: session.overview
    readonly property bool narrow: width < 725
    readonly property int pad: compact ? 9 : 15
    readonly property var aux: {
        const keys = []
        for (const section of session.routes[compact ? "quick" : "0"] ?? [])
            for (const key of section.keys)
                if (key.startsWith("aux.")) keys.push(key)
        return keys
    }
    spacing: compact ? 7 : 14

    component Datum: ColumnLayout {
        id: datum
        required property string key
        property string caption
        property color tint: Jade.text
        property int pixels: root.compact ? 14 : 17
        property string prefix: "summary-"
        Layout.fillWidth: true
        Layout.preferredWidth: 1
        spacing: 2
        Note { text: datum.caption; visible: text.length > 0; font.pixelSize: 12 }
        Note {
            objectName: datum.prefix + datum.key
            text: Readings.label(root.reading[datum.key])
            color: datum.tint
            font.pixelSize: datum.pixels
            font.weight: Font.Medium
        }
        Note {
            objectName: "error-" + datum.key
            text: Readings.problem(root.reading[datum.key])
            visible: text.length > 0
            font.pixelSize: 11
            color: Jade.amber
        }
    }
    RowLayout {
        Note {
            text: "Dashboard"
            font.pixelSize: root.compact ? 17 : 26
            font.weight: Font.DemiBold
            color: Jade.text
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
        rowSpacing: root.spacing
        Layout.fillWidth: true
        Card {
            Layout.fillHeight: true
            Layout.preferredWidth: 390
            Layout.minimumWidth: root.narrow ? 0 : 306
            title: root.compact ? "" : "App profile"
            pad: root.pad
            gap: root.compact ? 4 : 10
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
            ExecutionStatus { id: status; session: root.session }
            Note {
                text: root.session.execution.osResult || "OS power mode  ·  Manual only"
                visible: root.compact; font.pixelSize: 12
            }
            Choice {
                visible: root.compact
                objectName: "os-mode"
                Layout.fillWidth: true
                labels: ["Power saver", "Balanced", "Performance"]
                selection: -1
                enabled: root.session.execution.enabled
                onChosen: i => root.session.execution.os(i)
            }
            RowLayout {
                visible: root.compact
                Text { text: "Keyboard"; color: Jade.muted; font.pixelSize: 12 }
                Choice {
                    objectName: "brightness"
                    Layout.fillWidth: true
                    labels: ["Off", "Low", "Med", "High"]
                    selection: root.session.brightness
                    enabled: Req.fresh(root.reading["keyboard.max_brightness"]) === 3
                    onChosen: i => root.session.brightness = i
                }
            }
            Note {
                text: Readings.problem(root.reading["keyboard.max_brightness"])
                      || Readings.problem(root.reading["keyboard.brightness"])
                visible: root.compact && text.length > 0
                color: Jade.amber
                font.pixelSize: 11
            }
        }
        History {
            objectName: "thermalHistory"
            session: root.session
            compact: root.compact
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredWidth: 540
        }
    }
    Card {
        pad: root.pad
        gap: 6
        GridLayout {
            columns: 3
            columnSpacing: root.compact ? 6 : 16
            rowSpacing: 5
            Layout.fillWidth: true
            Repeater {
                model: [
                    ["CPU core", "apu.core.value"], ["APU skin", "apu.skin_apu.value"], ["dGPU skin", "apu.skin_dgpu.value"],
                    ["Native package", "cpu.package"], ["APU PPT", "apu.apu.value"], ["RX draw", "rx.power"]
                ]
                Datum {
                    required property var modelData
                    caption: modelData[0]
                    key: modelData[1]
                }
            }
        }
        RowLayout {
            Note {
                objectName: "summary-apu.stapm.limit"
                text: "STAPM limit  " + Readings.label(root.reading["apu.stapm.limit"])
                font.pixelSize: 12
            }
            Note {
                text: Readings.reportAge(root.session.report)
                horizontalAlignment: Text.AlignRight
                color: root.session.report.apuStale ? Jade.amber : Jade.muted
                font.pixelSize: 12
            }
        }
    }
    RowLayout {
        spacing: root.spacing
        Repeater {
            model: [
                ["CPU load", "cpu.load", "cpu.fastest", Jade.mint],
                ["RX load", "rx.busy", "rx.sclk", Jade.amber]
            ]
            Card {
                id: load
                required property var modelData
                Layout.fillHeight: true
                pad: root.pad
                gap: 5
                Datum { caption: load.modelData[0]; key: load.modelData[1]; tint: load.modelData[3] }
                Trend {
                    objectName: "load-" + load.modelData[1]
                    session: root.session
                    keys: [load.modelData[1]]
                    colors: [load.modelData[3]]
                    Layout.fillHeight: true
                    Layout.minimumHeight: 28
                }
                Datum {
                    key: load.modelData[2]
                    caption: key === "cpu.fastest" ? "Fastest core" : "SCLK"
                    pixels: 13
                }
            }
        }
        History {
            objectName: "fastHistory"
            session: root.session
            compact: root.compact
            power: true
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            Layout.fillHeight: true
        }
    }
    GridLayout {
        columns: width < 450 ? 1 : 2
        columnSpacing: root.spacing
        rowSpacing: root.spacing
        Layout.fillWidth: true
        Card {
            title: root.compact ? "" : "Fans"
            pad: root.pad
            gap: 5
            Layout.fillHeight: true
            RowLayout {
                Repeater {
                    model: ["fan.cpu.rpm", "fan.gpu.rpm"]
                    ColumnLayout {
                        id: fan
                        required property string modelData
                        Datum { key: fan.modelData; caption: key === "fan.cpu.rpm" ? "CPU fan" : "GPU fan" }
                        Meter {
                            Layout.fillWidth: true
                            field: root.reading[fan.modelData]
                            tint: fan.modelData === "fan.cpu.rpm" ? Jade.mint : Jade.amber
                        }
                    }
                }
            }
        }
        Card {
            title: "Other temperatures"
            pad: root.pad
            gap: 4
            Layout.fillHeight: true
            Note { text: "No additional sensors"; visible: root.aux.length === 0 }
            Repeater {
                model: root.aux
                RowLayout {
                    id: sensor
                    required property string modelData
                    Note { text: root.reading[sensor.modelData]?.label ?? sensor.modelData; font.pixelSize: 12 }
                    Datum { key: sensor.modelData; prefix: "field-"; pixels: 13 }
                }
            }
        }
    }
    Sections {
        id: sensors
        Layout.fillWidth: true
        page: 0
        compact: root.compact
        session: root.session
    }
}
