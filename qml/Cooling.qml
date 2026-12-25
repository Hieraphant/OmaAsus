pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import "Requests.js" as Req

GridLayout {
    id: root
    required property var session
    readonly property var book: session.book
    readonly property var r: session.readings
    property int channel: 0
    readonly property string group: channel === 0 ? "fan.cpu" : "fan.gpu"
    readonly property var draft: book.drafts[group] ?? ({})
    readonly property var readback: Req.fanPoints(r, group)
    readonly property var points: draft.curve ?? readback
    readonly property var mode: draft.mode ?? Req.fresh(r[group+".mode"])
    property var previous: []
    function saveCurve(p) {
        if (p.length !== 8) return
        previous = points
        book.edit(group,"mode","Custom (1)")
        book.edit(group,"curve",p)
        book.save(group)
    }
    readonly property int activeProfile: session.profile
    onActiveProfileChanged: { previous = []; chart.stop() }
    Layout.fillWidth: true
    columns: width >= 810 ? 2 : 1
    columnSpacing: 14; rowSpacing: 14
    ColumnLayout {
        Layout.fillWidth: true
        Layout.preferredWidth: 315
        Layout.alignment: Qt.AlignTop
        spacing: 14
        Card {
            title: "Fan selection"
            Choice {
                objectName: "fan"
                Layout.fillWidth: true; labels: ["CPU fan","GPU fan"]; selection: root.channel
                onChosen: i => { chart.stop(); root.previous = []; root.channel = i }
            }
            Metric { readings: root.r; fieldKey: "fan.table"; label: "Active ASUS table" }
            Metric { readings: root.r; fieldKey: root.group + ".mode"; label: "Firmware control" }
            Note {
                text: "Saved in " + root.book.names[root.book.active] + "  ·  " +
                    (root.book.current[root.group]?.mode ?? "Unmanaged")
            }
        }
        Card {
            title: "Live fan speeds"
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
    Card {
        Layout.preferredWidth: 720
        title: (root.channel ? "GPU" : "CPU") + " fan curve"
        subtitle: "Temperature in °C and fan duty in %. Saving changes only the local profile."
        Choice {
            objectName: "fan-mode"
            Layout.fillWidth: true; labels: ["Auto (2)","Custom (1)"]
            selection: labels.indexOf(root.mode)
            onChosen: i => {
                root.book.edit(root.group,"mode",labels[i])
                if (i && root.points.length === 8) root.book.edit(root.group,"curve",root.points)
                if (!i) root.book.edit(root.group,"curve","")
                if (!i || root.points.length === 8) root.book.save(root.group)
            }
        }
        Curve {
            id: chart
            points: root.points
            onFinished: curve => root.saveCurve(curve)
        }
        Note { text: "Presets · Saved on selection" }
        Flow {
            Layout.fillWidth: true; Layout.preferredWidth: 1; spacing: 6
            Repeater {
                model: ["Silent","Balanced","Performance"]
                JadeButton {
                    required property int index
                    required property string modelData
                    objectName: "preset-" + index
                    text: modelData
                    onClicked: root.saveCurve(Req.preset(index))
                }
            }
            JadeButton {
                text: "Undo"
                enabled: root.previous.length === 8
                onClicked: { root.saveCurve(root.previous); root.previous = [] }
            }
        }
        Note {
            text: "Firmware update inactive. The current table and OS power mode are unchanged."
            color: Jade.amber
        }
    }
}
