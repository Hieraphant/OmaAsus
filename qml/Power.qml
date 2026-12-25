pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import "Readings.js" as R
import "Requests.js" as Req

Card {
    id: root
    required property var session
    readonly property var draft: session.book.drafts.power ?? ({})
    readonly property bool valid: Req.power.every(f => !session.book.powerError(f[0], String(draft[f[0]] ?? "")))
    title: "Power & thermal limits"
    subtitle: "LIMIT is the reported setting. VALUE is the live reading. Blank leaves a setting unchanged."
    Actions {
        session: root.session; group: "power"; extraLoad: true; clearLabel: "Clear draft"
        canApply: root.valid && Object.keys(root.draft).length > 0
        valid: root.valid && Object.keys(root.session.book.pending.power ?? {}).length > 0
    }
    Note { text: "RyzenAdj behavior · No readback" }
    Choice {
        Layout.fillWidth: true
        objectName: "behavior"
        labels: ["Power saving","Max performance"]
        selection: labels.indexOf(root.draft.behavior)
        onChosen: i => root.session.book.edit("power","behavior", i === selection ? "" : labels[i])
    }
    GridLayout {
        id: tiles
        Layout.fillWidth: true
        objectName: "powerGrid"
        columns: width >= 652 ? 5 : Math.max(1, Math.floor((width + 7) / 138))
        columnSpacing: 7
        rowSpacing: 8
        Repeater {
            model: Req.power
            Rectangle {
                id: tile
                required property var modelData
                readonly property string key: modelData[0]
                readonly property string unit: modelData[2]
                readonly property bool single: ["stt_min","stapm_time","slow_time","prochot"].includes(key)
                readonly property var limit: root.session.readings["apu."+key+(single ? "" : ".limit")]
                readonly property var actual: root.session.readings["apu."+key+".value"]
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: 1
                implicitHeight: cells.implicitHeight + 16
                radius: 7; color: Jade.background; border.color: field.invalid ? Jade.amber : Jade.line
                ColumnLayout {
                    id: cells
                    x: 8; y: 8; width: Math.max(1,parent.width - 16)
                    spacing: 5
                    Note { text: tile.modelData[1] + " · " + tile.unit; color: Jade.text; font.pixelSize: 12; font.weight: Font.DemiBold }
                    Input {
                        id: field
                        objectName: "request-" + tile.key
                        caption: tile.modelData[1] + " (" + tile.unit + ")"
                        placeholderText: "—"
                        value: String(root.draft[tile.key] ?? "")
                        readonly property string error: root.session.book.powerError(tile.key, value)
                        invalid: !!error
                        onEdited: v => root.session.book.edit("power", tile.key, v)
                    }
                    Note {
                        text: tile.key === "prochot" ? "No readback" : "LIMIT  " + R.label(tile.limit)
                        font.pixelSize: 11; color: tile.limit?.stale ? Jade.amber : Jade.muted
                    }
                    Note {
                        visible: !tile.single; text: "VALUE  " + R.label(tile.actual)
                        color: tile.actual?.stale ? Jade.amber : Jade.mint; font.pixelSize: 11
                    }
                    Note {
                        visible: text.length > 0
                        color: Jade.amber; font.pixelSize: 11
                        text: tile.key === "prochot" ? "" : R.problem(tile.limit)
                             || (tile.single ? "" : R.problem(tile.actual))
                    }
                    Note {
                        visible: tile.key === "stapm_time"
                        text: "May stay at 1 s while STT is active."
                        font.pixelSize: 11
                    }
                    Note {
                        readonly property var saved: root.session.book.current.power?.[tile.key]
                        visible: saved !== undefined
                        text: "Saved  " + (saved ?? "") + " " + tile.unit
                        color: Jade.blue; font.pixelSize: 11
                    }
                    Note {
                        text: field.error || (tile.single && tile.key === "prochot" ? "" :
                                R.problem(tile.limit) || (tile.single ? "" : R.problem(tile.actual)))
                        objectName: "validation-" + tile.key
                        visible: text.length > 0
                        color: Jade.amber; font.pixelSize: 11
                    }
                }
            }
        }
    }
    SavedRows { book: root.session.book; group: "power" }
}
