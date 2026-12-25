pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import "Readings.js" as R
import "Requests.js" as Req

GridLayout {
    id: root
    required property var session
    Layout.fillWidth: true
    columns: width >= 825 ? 2 : 1
    columnSpacing: 14
    rowSpacing: 14
    Repeater {
        model: ["igpu", "rx"]
        Card {
            id: gpu
            required property string modelData
            readonly property bool discrete: modelData === "rx"
            readonly property string prefix: modelData + "."
            readonly property string pci: discrete ? Req.rx : Req.igpu
            readonly property var r: root.session.readings
            readonly property var book: root.session.book
            readonly property var draft: book.drafts[pci] ?? ({})
            readonly property var status: r[prefix + "status"]
            readonly property bool available: Req.fresh(status) === "active"
            readonly property string capError: discrete ? Req.capError(r, draft.cap) : ""
            readonly property var savedCap: book.current[pci]?.cap
            readonly property bool hasBadCap: !!draft.cap && !!capError
            readonly property bool modeChanged: draft.mode !== book.current[pci]?.mode
            property bool details: false
            property bool thresholds: false
            property bool clocks: false
            title: discrete ? "Radeon RX 7700S" : "Radeon 680M"
            accent: discrete ? Jade.amber : Jade.blue
            subtitle: pci + "  ·  " + R.label(status) + "  ·  " + R.age(status?.age)
            Note {
                text: gpu.status?.error || (gpu.available ? "" : "Device inactive. Stored requests are retained.")
                color: Jade.amber; visible: text.length > 0
            }
            GridLayout {
                Layout.fillWidth: true
                columns: width > 450 ? 3 : 2
                rowSpacing: 10; columnSpacing: 8
                Repeater {
                    model: gpu.discrete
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
            Note { text: "Requested performance level" }
            Pick {
                objectName: gpu.modelData + "-mode"
                caption: gpu.title + " performance request"
                model: Req.modes
                enabled: gpu.available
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
                    model: gpu.discrete ? [["cap","Current cap"],["cap_default","Default cap"],["cap_min","Minimum"],["cap_max","Maximum"]] : []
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
                invalid: gpu.hasBadCap
                placeholderText: "Cap in W · Blank leaves unchanged"
                onEdited: v => gpu.book.edit(gpu.pci,"cap",v.trim())
            }
            Note {
                visible: gpu.discrete && text.length > 0
                color: Jade.amber
                text: gpu.capError + (gpu.savedCap && Req.capError(gpu.r, gpu.savedCap)
                    ? " Saved cap " + gpu.savedCap + " W is outside valid limits or unavailable. Kept in profile." : "")
            }
            Actions {
                session: root.session; group: gpu.pci; reload: true; clearLabel: "Discard draft"
                modeOnly: gpu.discrete && !!gpu.capError
                valid: gpu.available && (!modeOnly || gpu.modeChanged)
                refresh: true
            }
            Flow {
                Layout.fillWidth: true; Layout.preferredWidth: 1; spacing: 6
                JadeButton { objectName: gpu.modelData+"-details"; text: "PCIe & memory"; selected: gpu.details; onClicked: gpu.details = !gpu.details }
                JadeButton { objectName: gpu.modelData+"-clocks"; text: "Clock tables"; selected: gpu.clocks; onClicked: gpu.clocks = !gpu.clocks }
                JadeButton { objectName: gpu.modelData+"-thresholds"; text: "Thresholds"; visible: gpu.discrete; selected: gpu.thresholds; onClicked: gpu.thresholds = !gpu.thresholds }
            }
            GridLayout {
                Layout.fillWidth: true
                visible: gpu.details || gpu.thresholds || gpu.clocks
                columns: width < 430 ? 1 : 2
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
