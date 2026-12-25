//! Resolve only the controls involved in this request. Client keys are
//! interpreted by the shared planner and never interpolated into paths.
use super::*;
use fa617nt_execution::RYZEN;
use fa617nt_telemetry::{
    DGPU, IGPU,
    Value::{Number, Text},
};
use std::collections::BTreeSet;

mod fans;
fn invalid(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::InvalidData, message.into())
}
fn integer(io: &mut dyn Io, path: &str) -> Result<u64> {
    io.read(path)?
        .parse()
        .map_err(|_| invalid(format!("Invalid {path}")))
}
fn numeric(out: &mut Registers, key: &str, n: Result<u64>, divisor: f64) {
    if let Ok(value) = n {
        out.insert(key.into(), Number(value as f64 / divisor));
    }
}
fn text(out: &mut Registers, key: &str, s: Result<String>) {
    if let Ok(value) = s {
        out.insert(key.into(), Text(value));
    }
}
fn check(io: &mut dyn Io, path: &str, expected: &str) -> Result<()> {
    let got = io.read(path)?;
    if got == expected {
        Ok(())
    } else {
        Err(invalid(format!(
            "{path} returned {got}, expected {expected}"
        )))
    }
}
fn unreadable(key: &str, e: Error) -> ResultInfo {
    ResultInfo::new(
        Outcome::Failed,
        format!("Sent but cannot verify {key} · {e}"),
        true,
    )
}
fn readback(io: &mut dyn Io, path: &str, expected: &str) -> std::result::Result<(), ResultInfo> {
    let got = io.read(path).map_err(|e| unreadable(path, e))?;
    if got == expected {
        Ok(())
    } else {
        Err(ResultInfo::mismatch(format!(
            "{path} returned {got}, expected {expected}"
        )))
    }
}
fn verify(io: &mut dyn Io, path: &str, expected: &str) -> ResultInfo {
    match readback(io, path, expected) {
        Ok(()) => ResultInfo::applied(format!("Verified {path}")),
        Err(issue) => issue,
    }
}
fn online(io: &mut dyn Io) -> Result<BTreeSet<u32>> {
    let mut ids = BTreeSet::new();
    for part in io.read(&format!("{CPU}/online"))?.split(',') {
        let (lo, hi) = part.split_once('-').unwrap_or((part, part));
        let (Ok(lo), Ok(hi)) = (lo.parse::<u32>(), hi.parse::<u32>()) else {
            return Err(invalid("Invalid online CPU list"));
        };
        if lo > hi || hi >= 8192 {
            return Err(invalid("Invalid CPU range"));
        }
        ids.extend(lo..=hi);
    }
    Ok(ids)
}
const POLICIES: [(&str, &str); 8] = [
    ("driver", "scaling_driver"),
    ("governor", "scaling_governor"),
    ("boost", "boost"),
    ("epp", "energy_performance_preference"),
    ("min", "scaling_min_freq"),
    ("max", "scaling_max_freq"),
    ("min_supported", "cpuinfo_min_freq"),
    ("max_supported", "cpuinfo_max_freq"),
];
fn cpu(io: &mut dyn Io, out: &mut Registers) {
    text(out, "cpu.smt", io.read(&format!("{CPU}/smt/control")));
    let Ok(ids) = online(io) else { return };
    out.insert("cpu.threads".into(), Number(ids.len() as f64));
    for id in ids {
        for (field, name) in POLICIES {
            let path = format!("{CPU}/cpu{id}/cpufreq/{name}");
            let key = format!("cpu.core.{id}.{field}");
            match field {
                "governor" | "epp" | "driver" => text(out, &key, io.read(&path)),
                "boost" => numeric(out, &key, integer(io, &path), 1.),
                _ => numeric(out, &key, integer(io, &path), 1000.),
            }
        }
    }
}

fn policy(io: &mut dyn Io, live: &Registers, writes: &[(String, Value)]) -> Result<ResultInfo> {
    let ids = online(io)?;
    let current: BTreeSet<_> = live
        .keys()
        .filter_map(|s| {
            s.strip_prefix("cpu.core.")?
                .strip_suffix(".driver")?
                .parse::<u32>()
                .ok()
        })
        .collect();
    if ids != current {
        return Ok(ResultInfo::blocked("CPU topology changed"));
    }
    let mut checks = Vec::new();
    for (key, value) in writes {
        let (id, field) = key
            .strip_prefix("cpu.core.")
            .and_then(|k| k.split_once('.'))
            .ok_or_else(|| invalid("Invalid CPU policy"))?;
        let id = id.parse::<u32>().map_err(|_| invalid("CPU id"))?;
        if !ids.contains(&id) {
            return Err(invalid("Offline CPU"));
        }
        let dir = format!("{CPU}/cpu{id}/cpufreq");
        let (name, native) = match (field, value) {
            ("governor", Text(s)) => ("scaling_governor", s.clone()),
            ("epp", Text(s)) => {
                check(io, &format!("{dir}/scaling_governor"), "powersave")?;
                ("energy_performance_preference", s.clone())
            }
            ("boost", Number(n)) => ("boost", n.to_string()),
            ("min" | "max", Number(n)) => {
                let khz = (*n * 1000.) as u64;
                let lo = integer(io, &format!("{dir}/cpuinfo_min_freq"))?;
                let hi = integer(io, &format!("{dir}/cpuinfo_max_freq"))?;
                let floor = field == "min";
                let opposite = if floor {
                    "scaling_max_freq"
                } else {
                    "scaling_min_freq"
                };
                let other = integer(io, &format!("{dir}/{opposite}"))?;
                if !(lo..=hi).contains(&khz) || (floor && khz > other) || (!floor && khz < other) {
                    return Ok(ResultInfo::blocked(format!(
                        "Frequency limits changed on CPU {id}"
                    )));
                }
                (
                    if floor {
                        "scaling_min_freq"
                    } else {
                        "scaling_max_freq"
                    },
                    khz.to_string(),
                )
            }
            _ => return Err(invalid("Unsupported CPU policy")),
        };
        let path = format!("{dir}/{name}");
        // Read again even for already matched values. A partially completed
        // multi-core edit can then be retried without replaying earlier writes.
        if io.read(&path)? != native {
            io.write(&path, &native)?;
        }
        checks.push((path, native));
    }
    if ids != online(io)? {
        return Ok(ResultInfo::new(
            Outcome::Failed,
            "Online CPUs changed during readback",
            true,
        ));
    }
    for (path, value) in checks {
        if let Err(issue) = readback(io, &path, &value) {
            return Ok(issue);
        }
    }
    Ok(ResultInfo::applied(format!(
        "Verified {} online CPUs",
        ids.len()
    )))
}

fn monitor(
    io: &mut dyn Io,
    root: &str,
    mut matches: impl FnMut(&mut dyn Io, &str) -> bool,
) -> Result<String> {
    let mut found = None;
    for entry in io.list(root)? {
        if !entry
            .strip_prefix("hwmon")
            .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        {
            continue;
        }
        let path = format!("{root}/{entry}");
        if matches(io, &path) && found.replace(path).is_some() {
            return Err(invalid(format!("Ambiguous monitor under {root}")));
        }
    }
    found.ok_or_else(|| invalid(format!("No matching monitor under {root}")))
}
fn amdgpu(io: &mut dyn Io, root: &str) -> Result<String> {
    monitor(io, &format!("{root}/hwmon"), |io, dir| {
        check(io, &format!("{dir}/name"), "amdgpu").is_ok()
    })
}
fn ppt(io: &mut dyn Io) -> Result<String> {
    monitor(io, &format!("{DGPU}/hwmon"), |io, dir| {
        check(io, &format!("{dir}/name"), "amdgpu").is_ok()
            && check(io, &format!("{dir}/power1_label"), "PPT").is_ok()
    })
}
fn gpu(io: &mut dyn Io, out: &mut Registers, root: &str, cap: bool) {
    let id = if root == DGPU { "rx" } else { "igpu" };
    let status = io.read(&format!("{root}/power/runtime_status"));
    let active = status.as_deref().is_ok_and(|s| s == "active");
    text(out, &format!("{id}.status"), status);
    out.insert(
        format!("{id}.identity"),
        Text(root.rsplit('/').next().unwrap().into()),
    );
    if !active {
        return;
    }
    if amdgpu(io, root).is_err() {
        out.remove(&format!("{id}.identity"));
        return;
    }
    text(
        out,
        &format!("{id}.mode"),
        io.read(&format!("{root}/power_dpm_force_performance_level")),
    );
    if cap
        && root == DGPU
        && let Ok(dir) = ppt(io)
    {
        out.insert("rx.power_label".into(), Text("PPT".into()));
        for key in ["cap", "cap_min", "cap_max"] {
            numeric(
                out,
                &format!("rx.{key}"),
                integer(io, &format!("{dir}/power1_{key}")),
                1e6,
            );
        }
    }
}
fn cap(io: &mut dyn Io, w: f64) -> Result<ResultInfo> {
    check(io, &format!("{DGPU}/power/runtime_status"), "active")?;
    let dir = ppt(io)?;
    let value = (w as u64)
        .checked_mul(1_000_000)
        .ok_or_else(|| invalid("Invalid cap"))?;
    let path = format!("{dir}/power1_cap");
    // The two µW endpoints must be the very last reads, even on Retry.
    let low = integer(io, &format!("{path}_min"));
    let high = integer(io, &format!("{path}_max"));
    if !(low?..=high?).contains(&value) {
        return Ok(ResultInfo::blocked("Outside current PPT bounds"));
    }
    io.write(&path, &value.to_string())?;
    Ok(verify(io, &path, &value.to_string()))
}

pub(super) fn collect(io: &mut dyn Io, request: &Request) -> Registers {
    let mut out = Registers::new();
    let fields = match request {
        Request::Apply(v) | Request::Profile(v) | Request::Retry(v) => v,
        Request::Panel(_) => {
            numeric(
                &mut out,
                "asus.panel_od",
                integer(io, &format!("{ASUS}/panel_od")),
                1.,
            );
            return out;
        }
        _ => return out,
    };
    let has = |prefix: &str| {
        fields
            .iter()
            .any(|(k, v)| !v.trim().is_empty() && k.starts_with(prefix))
    };
    if has("CPU · ") {
        cpu(io, &mut out);
    }
    if has("Cooling · ") {
        fans::collect(io, &mut out);
    }
    if has("Radeon 680M (") {
        gpu(io, &mut out, IGPU, false);
    }
    if has("RX 7700S (") {
        gpu(
            io,
            &mut out,
            DGPU,
            has("RX 7700S (0000:03:00.0) · Power cap"),
        );
    }
    if has("Keyboard · ") {
        for field in ["brightness", "max_brightness"] {
            numeric(
                &mut out,
                &format!("keyboard.{field}"),
                integer(io, &format!("{KEYBOARD}/{field}")),
                1.,
            );
        }
        if let Ok(packet) = io.read(&format!("{KEYBOARD}/kbd_rgb_mode")) {
            let parts = packet.split_whitespace().collect::<Vec<_>>();
            if let [
                a @ ("0" | "1"),
                b @ ("0" | "1" | "10"),
                "0",
                "0",
                "0",
                f @ ("0" | "1" | "2"),
            ] = parts.as_slice()
            {
                for (key, val) in [("persistence", a), ("effect", b), ("speed", f)] {
                    out.insert(format!("keyboard.{key}"), Number(val.parse().unwrap()));
                }
            }
        }
    }
    let mut standard = false;
    for (label, source) in RYZEN {
        let mut matches = fields
            .iter()
            .filter(|(k, v)| *k == format!("RyzenAdj · {label}") && !v.trim().is_empty());
        let Some((_, value)) = matches.next() else {
            continue;
        };
        if matches.next().is_some()
            || source.is_empty()
            || fa617nt_execution::ryzen_native(
                value,
                label.ends_with("(W)") || label.ends_with("(A)"),
            )
            .is_none()
        {
            continue;
        }
        if source.ends_with(".limit") {
            standard = true
        } else if let Ok(n) = ryzen::read(io, source) {
            out.insert(source.into(), Number(n));
        }
    }
    if standard && let Ok(values) = ryzen::read_limits(io) {
        out.extend(values.into_iter().map(|(k, v)| (k, Number(v))));
    }
    out
}
pub(super) fn commit(
    io: &mut dyn Io,
    live: &Registers,
    writes: &[(String, Value)],
) -> Result<ResultInfo> {
    let Some((key, value)) = writes.first() else {
        return Err(invalid("Empty hardware transaction"));
    };
    let (path, raw) = match (key.as_str(), value) {
        ("cpu.smt", Text(s)) => (format!("{CPU}/smt/control"), s.clone()),
        (k, _) if k.starts_with("cpu.core.") => return policy(io, live, writes),
        ("rx.cap", Number(n)) => return cap(io, *n),
        ("rx.mode" | "igpu.mode", Text(s)) => {
            let pci = if key == "rx.mode" { DGPU } else { IGPU };
            check(io, &format!("{pci}/power/runtime_status"), "active")?;
            amdgpu(io, pci)?;
            (
                format!("{pci}/power_dpm_force_performance_level"),
                s.clone(),
            )
        }
        ("asus.panel_od", Number(n)) => (format!("{ASUS}/panel_od"), n.to_string()),
        ("keyboard.brightness", Number(n)) => {
            if *n > integer(io, &format!("{KEYBOARD}/max_brightness"))? as f64 {
                return Ok(ResultInfo::blocked("Brightness maximum changed"));
            }
            (format!("{KEYBOARD}/brightness"), n.to_string())
        }
        ("keyboard.persistence", Number(0.)) => {
            let [_, (_, Number(effect)), (_, Number(speed))] = writes else {
                return Err(invalid("Incomplete temporary lighting packet"));
            };
            (
                format!("{KEYBOARD}/kbd_rgb_mode"),
                format!("0 {effect} 0 0 0 {speed}"),
            )
        }
        (k, _) if k.starts_with("fan.") => return fans::apply(io, live, writes),
        (k, Number(value)) if k.starts_with("apu.") => {
            let scale = if k.contains("skin_") || k == "apu.core.limit" || k.ends_with("_time") {
                1.
            } else {
                1000.
            };
            let n = (value * scale).round();
            if !(0.0..u32::MAX as f64).contains(&n) {
                return Err(invalid("Invalid native value"));
            }
            ryzen::set(io, k, n as u32)?;
            return Ok(match ryzen::read(io, k) {
                Ok(actual) if actual == *value => ResultInfo::applied(format!("Verified {k}")),
                Ok(actual) => {
                    ResultInfo::mismatch(format!("{k} returned {actual}, expected {value}"))
                }
                Err(e) => unreadable(k, e),
            });
        }
        _ => return Err(invalid("Unsupported hardware operation")),
    };
    io.write(&path, &raw)?;
    Ok(verify(io, &path, &raw))
}
