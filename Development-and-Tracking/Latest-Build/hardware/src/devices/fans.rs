//! ASUS curve providers are independent of the RPM sensor. Never issue
//! the factory reset operation, a generic PWM write or a table switch.
use super::*;
fn table(io: &mut dyn Io) -> Result<&'static str> {
    match integer(io, &format!("{ASUS}/throttle_thermal_policy"))? {
        0 => Ok("Balanced"),
        1 => Ok("Turbo"),
        2 => Ok("Silent"),
        _ => Err(invalid("Unknown ASUS table")),
    }
}
fn provider(io: &mut dyn Io, index: u8) -> Result<String> {
    monitor(io, &format!("{ASUS}/hwmon"), |io, dir| {
        let Ok(files) = io.list(dir) else {
            return false;
        };
        let prefix = format!("pwm{index}_auto_point");
        files.contains(&format!("pwm{index}_enable"))
            && (files.iter().any(|f| f.starts_with(&prefix))
                || check(io, &format!("{dir}/name"), "asus_custom_fan_curve").is_ok())
    })
}
fn fan(io: &mut dyn Io, out: &mut Registers, index: u8, name: &str) {
    let Ok(dir) = provider(io, index) else { return };
    let mode = match integer(io, &format!("{dir}/pwm{index}_enable")) {
        Ok(1) => "Custom (1)",
        Ok(2) => "Auto (2)",
        Ok(3) => "Reset (3)",
        _ => return,
    };
    out.insert(format!("fan.{name}.mode"), Text(mode.into()));
    for i in 1..=8 {
        for (field, suffix, max) in [("temp", "temp", 100), ("duty", "pwm", 255)] {
            if let Ok(n) = integer(io, &format!("{dir}/pwm{index}_auto_point{i}_{suffix}"))
                && n <= max
            {
                out.insert(
                    format!("fan.{name}.point{i}.{field}"),
                    Number(n as f64 * 100. / max as f64),
                );
            }
        }
    }
}
pub(super) fn collect(io: &mut dyn Io, out: &mut Registers) {
    if let Ok(label) = table(io) {
        out.insert("fan.table".into(), Text(label.into()));
    }
    fan(io, out, 1, "cpu");
    fan(io, out, 2, "gpu");
}

// Only compare configuration. Live watts, temperatures and fan speed may
// legitimately vary. Unreadable settings cannot be declared preserved.
fn guard(io: &mut dyn Io, index: u8) -> Registers {
    let mut state = Registers::new();
    if index == 1 {
        fan(io, &mut state, 2, "gpu")
    } else {
        fan(io, &mut state, 1, "cpu")
    }
    if let Ok(limits) = ryzen::read_limits(io) {
        state.extend(limits.into_iter().map(|(k, v)| (k, Number(v))));
    }
    if let Ok(w) = io.pmf() {
        state.insert("apu.stt_min".into(), Number(w));
    }
    if check(io, &format!("{DGPU}/power/runtime_status"), "active").is_ok()
        && let Ok(dir) = ppt(io)
    {
        numeric(
            &mut state,
            "rx.cap",
            integer(io, &format!("{dir}/power1_cap")),
            1.,
        );
    }
    state
}
pub(super) fn apply(
    io: &mut dyn Io,
    live: &Registers,
    writes: &[(String, Value)],
) -> Result<ResultInfo> {
    let index = if writes[0].0.starts_with("fan.cpu.") {
        1
    } else {
        2
    };
    let dir = provider(io, index)?;
    let Some(Text(expected)) = live.get("fan.table") else {
        return Err(invalid("Missing active ASUS table"));
    };
    let same = |io: &mut dyn Io| -> Result<()> {
        if table(io)? != expected {
            return Err(invalid(
                "ASUS table changed. Check the active table before retrying.",
            ));
        }
        Ok(())
    };
    same(io)?;
    let auto = writes.len() == 1;
    let before = auto.then(|| guard(io, index));
    let mut checks = vec![];
    for (key, val) in writes {
        let (path, raw) = match val {
            Text(s) if s == "Auto (2)" || s == "Custom (1)" => (
                format!("{dir}/pwm{index}_enable"),
                if auto { "2" } else { "1" }.to_owned(),
            ),
            Number(n) => {
                let (num, field) = key
                    .rsplit_once(".point")
                    .and_then(|(_, s)| s.split_once('.'))
                    .ok_or_else(|| invalid("Fan point"))?;
                let (suffix, raw) = match field {
                    "temp" => ("temp", *n as u8),
                    "duty" => ("pwm", (*n * 255. / 100.).round() as u8),
                    _ => return Err(invalid("Unknown curve field")),
                };
                (
                    format!("{dir}/pwm{index}_auto_point{num}_{suffix}"),
                    raw.to_string(),
                )
            }
            _ => return Err(invalid("Invalid curve activation")),
        };
        same(io)?;
        io.write(&path, &raw)?;
        checks.push((path, raw));
    }
    same(io)?;
    for (path, value) in checks {
        if let Err(issue) = readback(io, &path, &value) {
            return Ok(issue);
        }
    }
    if let Some(before) = before {
        let after = guard(io, index);
        same(io)?;
        if let Some((k, _)) = before
            .iter()
            .find(|(k, _)| after.get(*k).is_some_and(|v| before.get(*k) != Some(v)))
        {
            return Ok(ResultInfo::mismatch(format!("Auto changed {k}")));
        }
        let other = before.keys().filter(|k| k.starts_with("fan.")).count();
        if other != 17
            || !before.contains_key("rx.cap")
            || before.keys().filter(|k| k.ends_with(".limit")).count() != 11
            || before.keys().any(|k| !after.contains_key(k))
        {
            return Ok(ResultInfo::applied(
                "Auto verified. Preservation checks limited to readable settings",
            ));
        }
    }
    same(io)?;
    Ok(ResultInfo::applied(format!(
        "Verified fan {index} on {expected} table"
    )))
}
