pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import "Readings.js" as R
import "Requests.js" as Req

GridLayout {
    id: root
    required property var session
    readonly property var r: session.readings
    readonly property var book: session.book
    readonly property var draft: book.drafts.cpu ?? ({})
    readonly property var cores: {
        const list = []
        for (const section of session.routes["1"] ?? [])
            for (const key of section.keys)
                if (/^cpu\.core\.\d+\.mhz$/.test(key)) list.push(key.slice(0, -3))
        return list.sort((a,b) => Number(a.split(".")[2]) - Number(b.split(".")[2]))
    }
    function policy(key) {
        const values = cores.map(id => Req.fresh(r[id + key]))
        return values.length && values.every(v => v === values[0]) ? values[0] : undefined
    }
    function change(key, value) { book.edit("cpu", key, value) }
    readonly property string governor: draft.governor ?? policy("governor") ?? ""
    readonly property string epp: String(draft.epp ?? policy("epp") ?? "")
    readonly property var preferences: ["default", "performance", "balance_performance", "balance_power", "power"]
    readonly property int eppIndex: preferences.includes(epp) ? preferences.indexOf(epp) : epp ? 5 : -1
    readonly property var bounds: {
        const lows = cores.map(id => Req.fresh(r[id+"min_supported"]))
        const highs = cores.map(id => Req.fresh(r[id+"max_supported"]))
        const low = Math.ceil(Math.max(...lows)), high = Math.floor(Math.min(...highs))
        return Number.isFinite(low) && low > 0 && Number.isFinite(high) && high >= low ? [low,high] : []
    }
    readonly property string issue: {
        if (draft.epp !== undefined && governor !== "powersave") return "EPP requires Powersave."
        if (draft.epp !== undefined && !preferences.includes(draft.epp) &&
            (!/^\d+$/.test(draft.epp) || Number(draft.epp) > 255)) return "Custom EPP must be 0–255."
        if (draft.min === undefined && draft.max === undefined) return ""
        if (!bounds.length) return "The current range is unavailable."
        for (const id of cores) {
            const low = draft.min ?? Req.fresh(r[id+"min"]), high = draft.max ?? Req.fresh(r[id+"max"])
            if (low === undefined || high === undefined) return "Current limits unavailable."
            if (low > high || low < bounds[0] || high > bounds[1]) return "Check floor and ceiling against current limits."
        }
        return ""
    }
    Layout.fillWidth: true
    columns: width >= 940 ? 2 : 1
    columnSpacing: 14
    rowSpacing: 14
    ColumnLayout {
        Layout.fillWidth: true
        Layout.preferredWidth: 375
        Layout.alignment: Qt.AlignTop
        spacing: 14
        Card {
            title: R.label(root.r["cpu.model"])
            subtitle: "Cores  " + R.label(root.r["cpu.cores"]) + "  ·  Threads  " + R.label(root.r["cpu.threads"])
                      + "  ·  " + (root.policy("driver") ?? "Driver unavailable")
                      + "\nAMD P-state  " + R.label(root.r["cpu.pstate"])
            GridLayout {
                Layout.fillWidth: true
                columns: width < 305 ? 2 : 3
                Metric { readings: root.r; fieldKey: "cpu.tctl"; label: "Tctl" }
                Metric { readings: root.r; fieldKey: "cpu.fastest"; label: "Fastest core" }
                Metric { readings: root.r; fieldKey: "cpu.load"; label: "Load" }
            }
        }
        Card {
            title: "Power & scheduling"
            subtitle: "Save only the settings you edit."
            Note { text: "Governor  ·  " + (root.policy("governor") ?? "Mixed or unavailable") }
            Choice {
                objectName: "governor"
                Layout.fillWidth: true
                labels: ["Performance", "Powersave"]
                selection: ["performance", "powersave"].indexOf(root.governor)
                onChosen: i => {
                    root.change("governor", i ? "powersave" : "performance")
                    if (!i) root.change("epp", "")
                }
            }
            Note { text: "Energy performance preference" }
            Pick {
                objectName: "epp"
                caption: "Energy performance preference"
                enabled: root.governor === "powersave"
                model: ["Default","Performance","Balance → performance","Balance → power","Power","Custom"]
                currentIndex: root.eppIndex
                displayText: currentIndex < 0 ? "Unspecified" : currentText
                onActivated: i => root.change("epp", i === 5 ? "128" : root.preferences[i])
            }
            Note { visible: root.governor !== "powersave"; text: "Choose Powersave to edit EPP." }
            Input {
                objectName: "customEpp"
                visible: root.eppIndex === 5 && root.governor === "powersave"
                placeholderText: "Custom EPP · 0–255"
                value: visible ? (root.epp === " " ? "" : root.epp) : ""
                onEdited: v => root.change("epp", v || " ")
            }
            GridLayout {
                Layout.fillWidth: true
                columns: width > 315 ? 2 : 1
                columnSpacing: 12
                Repeater {
                    model: ["boost","smt"]
                    ColumnLayout {
                        id: toggle
                        required property string modelData
                        readonly property var actual: modelData === "boost"
                            ? Req.fresh(root.r["cpu.boost"]) ?? root.policy("boost") : Req.fresh(root.r["cpu.smt"])
                        readonly property int state: actual === "on" || actual === 1 ? 1 : actual === "off" || actual === 0 ? 0 : -1
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        Note { text: (toggle.modelData === "boost" ? "Core boost" : "SMT") +
                                     " · " + (toggle.state < 0 ? "Unknown" : toggle.state ? "On" : "Off") }
                        Choice {
                            Layout.fillWidth: true
                            objectName: "cpu-" + toggle.modelData
                            selection: root.draft[toggle.modelData] ?? toggle.state
                            labels: ["Off","On"]
                            onChosen: i => root.change(toggle.modelData, i)
                        }
                    }
                }
            }
            Repeater {
                model: ["max","min"]
                ColumnLayout {
                    id: freq
                    required property string modelData
                    readonly property var actual: root.policy(modelData)
                    readonly property var request: root.draft[modelData]
                    Layout.fillWidth: true
                    spacing: 1
                    RangeRow {
                        objectName: "cpu-" + freq.modelData
                        Layout.fillWidth: true
                        label: freq.modelData === "max" ? "Ceiling" : "Floor"
                        low: root.bounds[0] ?? 0
                        high: root.bounds[1] ?? 1
                        enabled: root.bounds.length === 2
                        unit: " MHz"
                        current: freq.request ?? freq.actual ?? low
                        valueLabel: freq.request === undefined && freq.actual === undefined ? "Unavailable" : current + unit
                        onAdjusted: v => root.change(freq.modelData, v)
                    }
                    Note {
                        visible: freq.request !== undefined
                        text: "Current  " + (freq.actual === undefined ? "Mixed or unavailable" : freq.actual + " MHz")
                    }
                }
            }
            Note {
                text: root.issue || (root.bounds.length ? root.bounds.join("–") + " MHz · Supported range" : "Range unavailable")
                color: root.issue ? Jade.amber : Jade.muted
            }
            Actions { group: "cpu"; session: root.session; valid: !root.issue && Object.keys(root.draft).length > 0 }
        }
        Card {
            title: "Logical cores"
            subtitle: "★ Preferred core"
            Repeater {
                model: root.cores
                ColumnLayout {
                    id: core
                    required property string modelData
                    Layout.fillWidth: true
                    RowLayout {
                        Note {
                            text: "CPU " + core.modelData.split(".")[2] +
                                  (Req.fresh(root.r[core.modelData + "preferred"]) === "Yes" ? "  ★" : "")
                            color: Jade.text
                        }
                        Text { text: R.label(root.r[core.modelData+"mhz"]); font.pixelSize: 13; color: Jade.blue }
                        Text { text: R.label(root.r[core.modelData+"load"]); font.pixelSize: 13; color: Jade.mint }
                    }
                    Meter { field: root.r[core.modelData+"load"]; Layout.fillWidth: true }
                }
            }
            Note { visible: !root.cores.length; text: "Core readings unavailable" }
        }
    }
    ColumnLayout {
        Layout.fillWidth: true
        Layout.preferredWidth: 728
        Layout.alignment: Qt.AlignTop
        spacing: 14
        History { session: root.session; objectName: "processorHistory"; processor: true; Layout.fillWidth: true }
        Card {
            title: "APU telemetry"
            subtitle: R.reportAge(root.session.report)
            GridLayout {
                Layout.fillWidth: true
                columns: width < 420 ? 2 : 3
                rowSpacing: 12
                Repeater {
                    model: [["apu.core.value","CPU core"],["apu.fast.value","Package · fast"],["apu.stapm.limit","Sustained limit"],
                            ["apu.skin_apu.value","APU skin"],["apu.skin_dgpu.value","dGPU skin"],["cpu.package","Native package"]]
                    Metric {
                        required property var modelData
                        readings: root.r; fieldKey: modelData[0]; label: modelData[1]
                    }
                }
            }
        }
        Power { session: root.session }
    }
}
