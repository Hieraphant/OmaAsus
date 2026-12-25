.pragma library

function number(n) {
    return String(Number(n.toFixed(3)))
}

function age(ms) {
    return ms >= 0 ? (ms / 1000).toFixed(1) + " s ago" : "No sample"
}

function reportAge(report) {
    return "RyzenAdj · " + age(report.apuAge) + (report.apuStale ? " · stale" : "")
}

const deviceLabels = {
    "asus.panel_od": ["Off", "On"],
    "keyboard.brightness": ["Off", "Low", "Med", "High"],
    "keyboard.effect": {0: "Off", 1: "Breathing", 10: "Strobing"},
    "keyboard.speed": ["Slow", "Medium", "Fast"],
    "keyboard.persistence": ["Temporary", "Saved to firmware"]
}

// Presentation only. The framework owns firmware pairing and validity.
function detail(key, field) {
    const platform = key.startsWith("asus.")
    if (platform && field?.stale) return "Unknown · stale"
    if (field?.value === undefined || field.stale) return label(field, platform)
    const name = deviceLabels[key]?.[field.value]
    return name ? name + " (" + label(field) + ")" : label(field)
}

function label(field, unknown) {
    if (!field) return unknown ? "Unknown" : "Unavailable"
    const suffix = field.stale ? " · stale" : ""
    if (field.value === undefined)
        return (unknown ? "Unknown" : "Unavailable") + suffix
    if (field.stale) return "Stale"
    if (typeof field.value === "string") return field.value
    if (field.unit === "rpm" && field.value === 0) return "Stopped · 0 RPM"
    const unit = field.unit === "rpm" ? "RPM" : field.unit
    return number(field.value) + (unit ? " " + unit : "")
}
