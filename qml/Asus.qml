pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import "Requests.js" as Req

GridLayout {
    id: root
    required property var session
    readonly property var r: session.readings
    readonly property var book: session.book
    readonly property var lighting: book.drafts.keyboard ?? ({})
    readonly property var maxLight: Req.fresh(r["keyboard.max_brightness"])
    Layout.fillWidth: true
    columns: width >= 830 ? 2 : 1
    columnSpacing: 14
    rowSpacing: 14
    Card {
        title: "ASUS platform"
        Metric { readings: root.r; fieldKey: "asus.gpu_mode"; label: "GPU Mode · Confirmed" }
        Choice {
            Layout.fillWidth: true
            objectName: "gpuMode"
            labels: ["Integrated", "Hybrid", "Ultimate"]
            selection: labels.indexOf(Req.fresh(root.r["asus.gpu_mode"]))
            enabled: selection >= 0
            onChosen: i => root.session.previewMode(i)
        }
        Note { text: "Select a target to preview its steps. The highlight follows firmware readback." }
        Note {
            objectName: "transition"
            text: root.session.modePreview
            color: Jade.amber; visible: text.length > 0
        }
        RowLayout {
            visible: root.session.modePreview.length > 0
            JadeButton { text: "Apply change"; objectName: "applyMode"; enabled: false }
            JadeButton { text: "Cancel"; objectName: "cancelMode"; onClicked: root.session.previewMode(-1) }
        }
        Metric { readings: root.r; fieldKey: "asus.sag"; label: "Smart Access Graphics · BIOS only" }
        Metric { readings: root.r; fieldKey: "asus.panel_od"; label: "Panel Overdrive" }
        Choice {
            objectName: "overdrive"
            Layout.fillWidth: true; enabled: false
            labels: ["Off","On"]
            selection: Req.fresh(root.r["asus.panel_od"]) ?? -1
        }
    }
    Card {
        accent: Jade.blue
        title: "Keyboard lighting"
        subtitle: "Edit a local draft. Brightness and effect are independent."
        Metric { readings: root.r; fieldKey: "keyboard.brightness"; label: "Current brightness" }
        Choice {
            objectName: "light"
            Layout.fillWidth: true
            selection: root.session.brightness
            labels: ["Off","Low","Med","High"].slice(0, (root.maxLight ?? 3) + 1)
            enabled: root.maxLight !== undefined
            onChosen: i => root.session.brightness = i
        }
        Note {
            objectName: "brightnessDraft"
            text: root.session.brightness >= 0
                ? "Brightness draft  " + root.session.brightness + " / " + (root.maxLight ?? "—") : "Brightness unavailable"
        }
        Metric { readings: root.r; fieldKey: "keyboard.effect"; label: "Current effect" }
        Choice {
            objectName: "effect"
            Layout.fillWidth: true; labels: ["Off","Breathing","Strobing"]
            selection: [0,1,10].indexOf(root.lighting.effect ?? Req.fresh(root.r["keyboard.effect"]))
            onChosen: i => root.book.edit("keyboard","effect",[0,1,10][i])
        }
        Metric { readings: root.r; fieldKey: "keyboard.speed"; label: "Current speed" }
        Choice {
            objectName: "speed"
            Layout.fillWidth: true; labels: ["Slow","Medium","Fast"]
            selection: root.lighting.speed ?? Req.fresh(root.r["keyboard.speed"]) ?? -1
            onChosen: i => root.book.edit("keyboard","speed",i)
        }
        Flow {
            Layout.fillWidth: true; Layout.preferredWidth: 1; spacing: 6
            JadeButton {
                text: "Save to profile"
                objectName: "keyboard-save"
                onClicked: {
                    for (const key of ["brightness","effect","speed"]) {
                        const value = Req.fresh(root.r["keyboard." + key])
                        if (root.lighting[key] === undefined && value !== undefined) root.book.edit("keyboard",key,value)
                    }
                    root.book.save("keyboard")
                }
            }
            JadeButton { text: "Revert"; onClicked: root.book.reset("keyboard",true) }
        }
    }
}
