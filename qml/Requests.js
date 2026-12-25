.pragma library

const igpu = "0000:78:00.0"
const rx = "0000:03:00.0"
const devices = {"cpu":"Processor", "power":"Power", "0000:78:00.0":"Radeon 680M",
                 "0000:03:00.0":"RX 7700S", "fan.cpu":"CPU fan", "fan.gpu":"GPU fan", "keyboard":"Keyboard"}
const modes = ["Unmanaged","Auto","Low","High","Standard","Min core clock","Min memory clock","Peak"]
const rawModes = ["","auto","low","high","profile_standard","profile_min_sclk","profile_min_mclk","profile_peak"]
const power = [
    ["stapm","Sustained","W"], ["fast","Fast PPT","W"], ["slow","Slow PPT","W"],
    ["apu","APU slow","W"], ["stt_min","Skin power","W"],
    ["stapm_time","STAPM time","s"], ["slow_time","Slow time","s"],
    ["core","Core limit","°C"], ["skin_apu","APU skin","°C"], ["skin_dgpu","dGPU skin","°C"],
    ["tdc_vdd","CPU TDC","A"], ["tdc_soc","SoC TDC","A"], ["edc_vdd","CPU EDC","A"],
    ["edc_soc","SoC EDC","A"], ["prochot","PROCHOT","raw"]
]
function fresh(field) {
    return field && !field.stale && !field.error ? field.value : undefined
}
function validPower(text, unit) {
    if (!text) return true
    const scaled = unit === "A" || unit === "W"
    const fraction = (String(text).split(".")[1] ?? "").replace(/0+$/, "")
    return /^(?:\d+(?:\.\d*)?|\.\d+)$/.test(text) && fraction.length <= (scaled ? 3 : 0)
        && Math.round(Number(text) * (scaled ? 1000 : 1)) < 4294967295
}
function capError(readings, text) {
    const lo = fresh(readings["rx.cap_min"]), hi = fresh(readings["rx.cap_max"])
    if (!Number.isFinite(lo) || !Number.isFinite(hi) || lo < 0 || hi < lo || Math.ceil(lo) > Math.floor(hi))
        return "Both current RX limits are required."
    if (text !== undefined && text !== "" && (!/^\d+$/.test(text) || Number(text) < lo || Number(text) > hi))
        return "Enter whole watts within the current limits."
    return ""
}

function savedRows(groups) {
    const rows = []
    for (const group of Object.keys(groups)) {
        for (const key of Object.keys(groups[group])) {
            if (group.startsWith("fan.") && key === "mode" && groups[group].curve) continue
            const value = groups[group][key]
            const tile = power.find(t => t[0] === key)
            let name = ({min:"Floor",max:"Ceiling",epp:"EPP",smt:"SMT",cap:"Power cap"})[key]
                ?? key[0].toUpperCase() + key.slice(1)
            let display = String(value)
            if (tile) { name = tile[1]; display += " " + tile[2] }
            if (key === "min" || key === "max") display += " MHz"
            if (key === "cap") display += " W"
            if (key === "curve") display = value.map(p => p[0] + "° / " + p[1] + "%").join("  ·  ")
            if (key === "boost" || key === "smt") display = Number(value) ? "On" : "Off"
            if (group === "keyboard") {
                const labels = {effect:{0:"Off",1:"Breathing",10:"Strobing"},speed:["Slow","Medium","Fast"],
                                brightness:["Off","Low","Med","High"]}
                display = labels[key]?.[value] ?? display
            }
            rows.push({group, key, name:devices[group]+" · "+name, display})
        }
    }
    return rows
}

function preset(index) {
    const anchors = [
        [[30,20],[50,30],[65,45],[75,70],[85,100]],
        [[30,30],[50,40],[60,55],[70,75],[80,100]],
        [[30,40],[45,55],[55,70],[65,85],[75,100]]
    ][index]
    const result = []
    for (let i=0; i<8; ++i) {
        const x = 30 + (anchors[4][0] - 30) * i / 7
        let j = 1
        while (j < 4 && anchors[j][0] < x) ++j
        const a = anchors[j-1], b = anchors[j]
        result.push([Math.round(x), Math.round(a[1] + (x-a[0])*(b[1]-a[1])/(b[0]-a[0]))])
    }
    return result
}

// Work in whole degrees and percentages. Leave room for every neighbor.
function movePoint(points, index, temperature, duty) {
    const out = points.map(p => [p[0],p[1]])
    out[index] = [Math.max(index, Math.min(93 + index, Math.round(temperature))),
                  Math.max(0, Math.min(100, Math.round(duty)))]
    for (let i=index+1; i<8; ++i) {
        out[i][0] = Math.max(out[i][0], out[i-1][0]+1)
        out[i][1] = Math.max(out[i][1], out[i-1][1])
    }
    for (let i=index-1; i>=0; --i) {
        out[i][0] = Math.min(out[i][0], out[i+1][0]-1)
        out[i][1] = Math.min(out[i][1], out[i+1][1])
    }
    return out
}

function fanPoints(r, group) {
    const result = []
    for (let i=1; i<=8; ++i) {
        const prefix = group + ".point" + i
        const t = fresh(r[prefix+".temp"]), d = fresh(r[prefix+".duty"])
        if (!Number.isFinite(t) || !Number.isFinite(d) ||
            (i > 1 && (t <= result[i-2][0] || Math.round(d) < result[i-2][1]))) return []
        result.push([t,Math.round(d)])
    }
    return result
}
