.pragma library

function label(sample, key, unit) {
    if (!Number.isFinite(sample[key])) return "Unavailable"
    const suffix = sample.stale.indexOf(key) >= 0 ? " · stale" : ""
    return sample[key] + unit + suffix
}
