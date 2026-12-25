pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import "Requests.js" as Req

GridLayout {
    id: root
    required property var session
    property bool compact: false
    readonly property var book: session.book
    readonly property var r: session.readings
    property int channel: 0
    readonly property string group: channel === 0 ? "fan.cpu" : "fan.gpu"
    readonly property var draft: book.drafts[group] ?? ({})
    readonly property var readback: Req.fanPoints(r, group)
    readonly property var points: draft.curve ?? readback
    readonly property var mode: draft.mode ?? Req.fresh(r[group+".mode"])
    readonly property bool editing: draft.mode === "Custom (1)"
    readonly property int activeProfile: session.profile
    onActiveProfileChanged: chart.stop()
    onEditingChanged: if (!editing) chart.stop()
    Layout.fillWidth: true
    columns: width >= 810 ? 2 : 1
    columnSpacing: 14; rowSpacing: root.compact ? 8 : 14
    ColumnLayout {
        Layout.fillWidth: true
        Layout.preferredWidth: 315
        Layout.alignment: Qt.AlignTop
        spacing: 14
        Card {
            pad: root.compact ? 10 : 16
            gap: root.compact ? 6 : 10
            title: "Fan selection"
            Choice {
                objectName: "fan"
                Layout.fillWidth: true; labels: ["CPU fan","GPU fan"]; selection: root.channel
                onChosen: i => { chart.stop(); root.channel = i }
            }
            GridLayout {
                Layout.fillWidth: true
                columns: root.compact ? 2 : 1
                Metric { readings: root.r; fieldKey: "fan.table"; label: "Active ASUS table" }
                Metric { readings: root.r; fieldKey: root.group + ".mode"; label: "Firmware control" }
            }
        }
        Card {
            pad: root.compact ? 10 : 16
            gap: root.compact ? 6 : 10
            title: "Live fan speeds"
            GridLayout {
                Layout.fillWidth: true
                columns: root.compact ? 2 : 1
                columnSpacing: 12
                Repeater {
                    model: ["fan.cpu.rpm","fan.gpu.rpm"]
                    ColumnLayout {
                        id: fan
                        required property string modelData
                        Layout.fillWidth: true
                        Metric {
                            readings: root.r; fieldKey: fan.modelData
                            label: fan.modelData === "fan.cpu.rpm" ? "CPU fan 1" : "GPU fan 2"
                        }
                        Meter { Layout.fillWidth: true; field: root.r[fan.modelData] }
                    }
                }
            }
        }
    }
    Card {
        pad: root.compact ? 10 : 16
        gap: root.compact ? 6 : 10
        Layout.preferredWidth: 720
        title: (root.channel ? "GPU" : "CPU") + " fan curve"
        subtitle: root.editing ? "Temperature in °C and duty in %. Edits save locally." : ""
        Choice {
            objectName: "fan-mode"
            Layout.fillWidth: true; labels: ["Auto (2)","Custom (1)"]
            selection: labels.indexOf(root.mode)
            onChosen: i => {
                chart.stop()
                root.book.selectFanMode(root.group, i === 1, root.readback)
            }
        }
        Note {
            visible: !root.editing
            text: root.mode === "Auto (2)" ? "Firmware controls this fan. Select Custom to edit its curve."
                : "Select Custom to start editing this fan."
        }
        Curve {
            visible: root.editing
            enabled: root.editing
            compact: root.compact
            id: chart
            points: root.points
            onFinished: curve => { if (root.editing) root.book.setCurve(root.group, curve) }
        }
        Note { visible: root.editing; text: "Presets · Saved on selection" }
        Flow {
            enabled: root.editing
            visible: root.editing
            Layout.fillWidth: true; Layout.preferredWidth: 1; spacing: 6
            Repeater {
                model: ["Silent","Balanced","Performance"]
                JadeButton {
                    required property int index
                    required property string modelData
                    objectName: "preset-" + index
                    text: modelData
                    onClicked: root.book.setCurve(root.group, Req.preset(index))
                }
            }
            JadeButton {
                text: "Undo"
                objectName: "undo-curve"
                enabled: root.book.curveUndo[root.group] !== undefined
                onClicked: root.book.setCurve(root.group, [], true)
            }
        }
        Note {
            text: root.session.execution.enabled
                ? "Saves locally, then checks the selected fan against the simulated firmware table."
                : "Local edits only. Firmware updates disabled."
            color: Jade.amber
        }
        SavedRows { book: root.book; group: root.group }
    }
}
