pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import "Requests.js" as Req

GridLayout {
    id: root
    required property var session
    property bool compact: false
    readonly property var r: session.readings
    readonly property var book: session.book
    readonly property var lighting: book.drafts.keyboard ?? ({})
    readonly property var maxLight: Req.fresh(r["keyboard.max_brightness"])
    Layout.fillWidth: true
    columns: width >= 830 ? 2 : 1
    columnSpacing: 14
    rowSpacing: root.compact ? 8 : 14
    Card {
        pad: root.compact ? 10 : 16
        gap: root.compact ? 6 : 10
        title: "ASUS platform"
        Metric { readings: root.r; fieldKey: "asus.gpu_mode"; label: "GPU Mode · Confirmed" }
        Choice {
            Layout.fillWidth: true
            id: modeChoice
            objectName: "gpuMode"
            labels: ["Integrated", "Hybrid", "Ultimate"]
            selection: labels.indexOf(Req.fresh(root.r["asus.gpu_mode"]))
            enabled: selection >= 0 && !root.session.execution.restart
            onChosen: i => root.session.previewMode(i)
        }
        GridLayout {
            Layout.fillWidth: true; columns: 3
            Repeater {
                model: ["Radeon 680M", "680M + RX 7700S", "RX 7700S"]
                Note {
                    required property string modelData
                    horizontalAlignment: Text.AlignHCenter
                    text: modelData; font.pixelSize: 11
                }
            }
        }
        Note {
            text: root.session.execution.restart ? "Awaiting verification after simulated restart." : Req.fresh(root.r["asus.gpu_mode"]) && modeChoice.enabled
                ? "Choose a target to preview the transition. The confirmed mode stays selected."
                : "GPU Mode unavailable · Waiting for a valid firmware pair."
        }
        Note {
            objectName: "transition"
            text: root.session.modePreview
            color: Jade.amber; visible: text.length > 0
        }
        RowLayout {
            visible: root.session.modePreview.length > 0
            JadeButton {
                text: "Apply change"; objectName: "applyMode"
                enabled: root.session.execution.enabled && !root.session.execution.busy
                onClicked: root.session.confirmMode()
            }
            JadeButton { text: "Cancel"; objectName: "cancelMode"; onClicked: root.session.previewMode(-1) }
        }
        Metric { readings: root.r; fieldKey: "asus.sag"; label: "Smart Access Graphics · BIOS only" }
        Metric { readings: root.r; fieldKey: "asus.panel_od"; label: "Panel Overdrive" }
        Choice {
            objectName: "overdrive"
            Layout.fillWidth: true
            enabled: root.session.execution.enabled && selection !== -1
            onChosen: i => root.session.execution.overdrive(i)
            labels: ["Off","On"]
            selection: Req.fresh(root.r["asus.panel_od"]) ?? -1
        }
    }
    Card {
        pad: root.compact ? 10 : 16
        gap: root.compact ? 6 : 10
        accent: Jade.blue
        title: "Keyboard lighting"
        subtitle: root.session.execution.enabled ? "Immediate simulated changes. Save separately." : "Local draft only."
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
            id: effectChoice
            objectName: "effect"
            Layout.fillWidth: true; labels: ["Off","Breathing","Strobing"]
            selection: [0,1,10].indexOf(root.lighting.effect ?? Req.fresh(root.r["keyboard.effect"]))
            onChosen: i => root.session.execution.light("effect",[0,1,10][i])
        }
        Metric { readings: root.r; fieldKey: "keyboard.speed"; label: "Current speed" }
        Choice {
            id: speedChoice
            objectName: "speed"
            Layout.fillWidth: true; labels: ["Slow","Medium","Fast"]
            selection: root.lighting.speed ?? Req.fresh(root.r["keyboard.speed"]) ?? -1
            onChosen: i => root.session.execution.light("speed",i)
        }
        Note {
            objectName: "lightingPreview"
            color: Jade.blue
            text: "Draft  ·  " + (["Off","Low","Med","High"][root.session.brightness] ?? "Unknown brightness")
                + " brightness  ·  Effect " + (effectChoice.labels[effectChoice.selection] ?? "unspecified")
                + "  ·  " + (speedChoice.labels[speedChoice.selection] ?? "Unknown speed")
        }
        Note { visible: effectChoice.selection === 0; text: "Effect Off stops animation. Brightness stays independent." }
        Flow {
            Layout.fillWidth: true; Layout.preferredWidth: 1; spacing: 6
            JadeButton {
                text: "Save to profile"
                objectName: "keyboard-save"
                enabled: !!root.book.pending.keyboard
                onClicked: root.book.save("keyboard")
            }
            JadeButton { text: "Revert"; onClicked: root.book.reset("keyboard",true) }
        }
        SavedRows { book: root.book; group: "keyboard" }
    }
}
