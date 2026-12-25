pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import "Readings.js" as R
import "Requests.js" as Req

GridLayout {
    id: root
    required property var session
    property bool compact: false
    property int selectedGpu: 1
    Layout.fillWidth: true
    columns: 1
    columnSpacing: 14
    rowSpacing: root.compact ? 8 : 14
    Choice {
        visible: root.compact
        Layout.fillWidth: true
        objectName: "device"
        labels: ["Radeon 680M", "RX 7700S"]
        selection: root.selectedGpu
        onChosen: index => root.selectedGpu = index
    }
    Repeater {
        model: ["igpu", "rx"]
        Card {
            pad: root.compact ? 10 : 16
            gap: root.compact ? 6 : 10
            id: gpu
            required property int index
            visible: !root.compact || index === root.selectedGpu
            required property string modelData
            readonly property bool discrete: modelData === "rx"
            readonly property string prefix: modelData + "."
            readonly property string pci: discrete ? Req.rx : Req.igpu
            readonly property var r: root.session.readings
            readonly property var book: root.session.book
            readonly property var draft: book.drafts[pci] ?? ({})
            readonly property var status: r[prefix + "status"]
            readonly property bool available: Req.fresh(status) === "active"
            readonly property bool modeReady: available && !!Req.fresh(r[prefix + "mode"])
            readonly property bool verified: Req.fresh(r["rx.power_label"]) === "PPT"
            readonly property string capError: discrete ? Req.capError(r, draft.cap) : ""
            readonly property var savedCap: book.current[pci]?.cap
            readonly property var changes: book.pending[pci] ?? ({})
            property bool details: false
            property bool thresholds: false
            property bool clocks: false
            title: discrete ? "Radeon RX 7700S" : "Radeon 680M"
            accent: discrete ? Jade.amber : Jade.blue
            subtitle: pci + "  ·  " + R.label(status) + "  ·  " + R.age(status?.age)
            Note {
                text: gpu.available ? "" : (gpu.status?.value === "suspended" ? "GPU asleep" : "Device unavailable") + " · Saved requests are retained."
                color: Jade.amber; visible: text.length > 0
            }
            Note {
                visible: gpu.available && !gpu.modeReady
                text: "Performance control unavailable. Refresh to check the current level."
                color: Jade.amber
            }
            Note {
                visible: gpu.discrete && !gpu.verified && gpu.available
                text: "Unverified RX power channel · Cap readings are raw diagnostics."
                color: Jade.amber
            }
            GridLayout {
                Layout.fillWidth: true
                columns: width >= 820 ? 2 : 1
                columnSpacing: 26; rowSpacing: 10
                ColumnLayout {
                    Layout.fillWidth: true; Layout.preferredWidth: 1
                    Layout.alignment: Qt.AlignTop; spacing: 10
                    GridLayout {
                        Layout.fillWidth: true
                        columns: width > 420 ? 3 : 2
                        rowSpacing: 10; columnSpacing: 8
                        Repeater {
                            model: root.compact ? [["busy","Load"],["edge","Edge"],["vram_used","VRAM used"]]
                                : gpu.discrete
                                ? [["busy","Load"],["edge","Edge"],["vram_used","VRAM used"],["sclk","SCLK"],["mclk","MCLK"],
                                   ["vddgfx","Core voltage"],["junction","Hotspot"],["mem","VRAM temp"],["power","Average draw"]]
                                : [["busy","Load"],["edge","Edge"],["vram_used","VRAM used"],["sclk","SCLK"],["vddgfx","Shared VDDGFX"],
                                   ["vddnb","SoC voltage"],["power","APU input · PPT"],["power_average","APU average"]]
                            Metric {
                                required property var modelData
                                readings: gpu.r; fieldKey: gpu.prefix + modelData[0]; label: modelData[1]; tint: gpu.accent
                            }
                        }
                    }
                    Meter { field: gpu.r[gpu.prefix + "busy"]; tint: gpu.accent; Layout.fillWidth: true }
                    Metric { readings: gpu.r; fieldKey: gpu.prefix + "mode"; label: "Current performance level" }
                }
                ColumnLayout {
                    Layout.fillWidth: true; Layout.preferredWidth: 1
                    Layout.alignment: Qt.AlignTop; spacing: 8
                    Note { text: "Requested performance level" }
                    Pick {
                        objectName: gpu.modelData + "-mode"
                        caption: gpu.title + " performance request"
                        model: Req.modes
                        enabled: gpu.modeReady
                        currentIndex: Req.rawModes.indexOf(gpu.draft.mode ?? "")
                        onActivated: i => gpu.book.edit(gpu.pci, "mode", Req.rawModes[i])
                    }
                    Note {
                        visible: !gpu.discrete
                        text: "A 680M override also affects shared fabric and SoC clocks. The package input includes CPU and integrated graphics."
                    }
                    GridLayout {
                        visible: gpu.discrete
                        Layout.fillWidth: true
                        columns: 2
                        rowSpacing: 9
                        Repeater {
                            model: !gpu.discrete ? [] : [[root.compact ? "power" : "cap_default",root.compact ? "Average draw" : "Default cap"],["cap","Current cap"],["cap_min","Minimum"],["cap_max","Maximum"]]
                            Metric {
                                required property var modelData
                                readings: gpu.r; fieldKey: "rx." + modelData[0]; label: modelData[1]
                            }
                        }
                    }
                    Input {
                        visible: gpu.discrete
                        objectName: gpu.modelData + "-cap"
                        enabled: gpu.discrete && gpu.available && !Req.capError(gpu.r, "")
                        value: String(gpu.draft.cap ?? "")
                        invalid: !!gpu.draft.cap && !!gpu.capError
                        placeholderText: "Cap in W · Blank leaves unchanged"
                        onEdited: v => gpu.book.edit(gpu.pci,"cap",v.trim())
                    }
                    Note {
                        visible: gpu.discrete && text.length > 0
                        color: Jade.amber
                        text: gpu.capError + (gpu.savedCap && Req.capError(gpu.r, gpu.savedCap)
                            ? " Saved cap " + gpu.savedCap + " W is outside valid limits or unavailable. Kept in profile." : "")
                    }
                }
            }
            Actions {
                session: root.session; group: gpu.pci; reload: true; clearLabel: "Discard draft"
                allowMode: gpu.modeReady
                canApply: gpu.available && ((gpu.modeReady && !!gpu.draft.mode) || (!modeOnly && gpu.draft.cap !== undefined))
                modeOnly: gpu.discrete && !!gpu.capError
                valid: gpu.available && ((gpu.modeReady && !!gpu.changes.mode) || (!modeOnly && gpu.changes.cap !== undefined))
            }
            SavedRows { book: gpu.book; group: gpu.pci }
            Flow {
                Layout.fillWidth: true; Layout.preferredWidth: 1; spacing: 6
                JadeButton { objectName: gpu.modelData+"-details"; text: "PCIe & memory"; selected: gpu.details; onClicked: gpu.details = !gpu.details }
                JadeButton { objectName: gpu.modelData+"-clocks"; text: "Clock tables"; selected: gpu.clocks; onClicked: gpu.clocks = !gpu.clocks }
                JadeButton { objectName: gpu.modelData+"-thresholds"; text: "Thresholds"; visible: gpu.discrete; selected: gpu.thresholds; onClicked: gpu.thresholds = !gpu.thresholds }
            }
            GridLayout {
                Layout.fillWidth: true
                visible: gpu.details || gpu.thresholds || gpu.clocks
                columns: width < 430 ? 1 : width > 950 ? 6 : 3
                rowSpacing: 12; columnSpacing: 16
                Repeater {
                    model: {
                        const fields = []
                        for (const section of root.session.routes["2"] ?? []) {
                            for (const key of section.keys) {
                                if (!key.startsWith(gpu.prefix)) continue
                                if (key.includes(".pp_") ? gpu.clocks
                                    : /\.(crit|crit_hyst|emergency)$/.test(key) ? gpu.thresholds
                                    : gpu.details && /link|gtt|vram|vcn_busy|mem_busy|smartshift|d3cold|power_label|vendor/.test(key))
                                    fields.push(key)
                            }
                        }
                        return fields
                    }
                    Metric {
                        required property string modelData
                        readings: gpu.r
                        fieldKey: modelData
                        label: (field?.label ?? fieldKey).split(" · ").pop()
                    }
                }
            }
            Note {
                visible: gpu.clocks
                text: "An asterisk marks the active driver state. Measured clocks come from the frequency sensors."
            }
        }
    }
}
