//! Profile keys form a strict allowlist. Manual actions (including GPU Mode,
//! panel and OS power mode) cannot be smuggled into a saved profile.
use super::*;
use std::collections::BTreeSet;

const RX: &str = "RX 7700S (0000:03:00.0) · Performance mode";
const IGPU: &str = "Radeon 680M (0000:78:00.0) · Performance mode";
const CAP: &str = "RX 7700S (0000:03:00.0) · Power cap (W)";
const CPU_FAN: &str = "Cooling · CPU fan";
const GPU_FAN: &str = "Cooling · GPU fan";
const LEVEL: &str = "Keyboard · Brightness";
const EFFECT: &str = "Keyboard · Effect";
const SPEED: &str = "Keyboard · Speed";
const EFFECTS: [(&str, u8); 3] = [("Off", 0), ("Breathing", 1), ("Strobing", 10)];
const SPEEDS: [(&str, u8); 3] = [("Slow", 0), ("Medium", 1), ("Fast", 2)];

/// Dependencies are scoped to the batch. An absent fan request imposes no
/// condition. A failed fan blocks increases on its own side only.
#[derive(Default)]
pub(super) struct Cooling {
    pub cpu_failed: bool,
    pub gpu_failed: bool,
}

impl Batch<'_> {
    pub(super) fn settings(&mut self, items: Vec<(String, String)>) -> Report {
        let mut report = Report::default();
        let mut settings = Settings::new();
        let mut duplicate = BTreeSet::new();
        for (key, value) in items {
            if !value.trim().is_empty() && settings.insert(key.clone(), value).is_some() {
                duplicate.insert(key);
            }
        }
        let mut cooling = Cooling::default();
        for key in duplicate {
            if let Some(value) = settings.remove(&key) {
                report.add(&key, &value, &ResultInfo::invalid("Duplicate setting"));
                cooling.cpu_failed |= key == CPU_FAN;
                cooling.gpu_failed |= key == GPU_FAN;
            }
        }
        for (fan, key, failed) in [
            ("cpu", CPU_FAN, &mut cooling.cpu_failed),
            ("gpu", GPU_FAN, &mut cooling.gpu_failed),
        ] {
            if let Some(value) = settings.remove(key) {
                let result = self.fan(fan, &value);
                *failed = !result.verified();
                report.add(key, &value, &result);
            }
        }
        self.processor(&mut settings, &mut report, &cooling);
        for key in [IGPU, RX, CAP, LEVEL] {
            if let Some(value) = settings.remove(key) {
                let result = match key {
                    LEVEL => self.brightness(&value),
                    _ => self.graphics(key, &value, &cooling),
                };
                report.add(key, &value, &result);
            }
        }
        let effect = settings.remove(EFFECT);
        let speed = settings.remove(SPEED);
        if effect.is_some() || speed.is_some() {
            let result = self.animation(effect.as_deref(), speed.as_deref());
            for (key, value) in [(EFFECT, effect), (SPEED, speed)] {
                if let Some(raw) = value {
                    report.add(key, &raw, &result);
                }
            }
        }
        for (key, value) in settings {
            report.add(&key, &value, &ResultInfo::invalid("Unsupported setting"));
        }
        report
    }

    fn graphics(&mut self, key: &str, value: &str, cooling: &Cooling) -> ResultInfo {
        let (gpu, pci, failed) = if key == IGPU {
            ("igpu", "0000:78:00.0", cooling.cpu_failed)
        } else {
            ("rx", "0000:03:00.0", cooling.gpu_failed)
        };
        if self.text(&format!("{gpu}.identity")) != Some(pci) {
            return ResultInfo::blocked(format!("PCI device {pci} unavailable"));
        }
        match self.text(&format!("{gpu}.status")) {
            Some("active") => {}
            Some("suspended") => return ResultInfo::blocked("GPU sleeping"),
            _ => return ResultInfo::blocked("GPU runtime unavailable"),
        }
        if key == CAP {
            let Some(n) = whole(value) else {
                return ResultInfo::invalid("Use whole watts");
            };
            if self.text("rx.power_label") != Some("PPT") {
                return ResultInfo::blocked("PPT channel unverified");
            }
            let (Some(lo), Some(hi)) = (self.number("rx.cap_min"), self.number("rx.cap_max"))
            else {
                return ResultInfo::blocked("Both current cap limits are required");
            };
            if lo < 0.0 || lo.ceil() > hi.floor() || hi > (u64::MAX / 1_000_000) as f64 {
                return ResultInfo::blocked("Invalid live cap limits");
            }
            // hwmon speaks µW. Recover its integer limits from the same
            // fresh sample, without rounding either edge to a whole watt.
            let bounds = (lo * 1_000_000.0).round() as u64..=(hi * 1_000_000.0).round() as u64;
            if !n
                .checked_mul(1_000_000)
                .is_some_and(|uw| bounds.contains(&uw))
            {
                return ResultInfo::blocked(format!("{n} W outside {lo}–{hi} W"));
            }
            let Some(current) = self.number("rx.cap") else {
                return ResultInfo::blocked("Power cap unavailable");
            };
            if failed && n as f64 > current {
                return ResultInfo::blocked("GPU fan update required before raising the cap");
            }
            return self.commit(
                vec![("rx.cap".into(), Value::Number(n as f64))],
                format!("Verified {n} W"),
            );
        }
        if !matches!(
            value,
            "auto"
                | "high"
                | "low"
                | "profile_standard"
                | "profile_min_sclk"
                | "profile_min_mclk"
                | "profile_peak"
        ) {
            return ResultInfo::invalid("Unsupported GPU performance mode");
        }
        let mode = format!("{gpu}.mode");
        let Some(current) = self.text(&mode) else {
            return ResultInfo::blocked("GPU performance mode unavailable");
        };
        if failed && matches!(value, "high" | "profile_peak") && current != value {
            return ResultInfo::blocked(format!(
                "{} fan update required",
                if gpu == "rx" { "GPU" } else { "CPU" }
            ));
        }
        self.commit(
            vec![(mode, Value::Text(value.into()))],
            format!("Verified {value} on {pci}"),
        )
    }

    fn fan(&mut self, fan: &str, raw: &str) -> ResultInfo {
        let Some(table @ ("Balanced" | "Turbo" | "Silent")) = self.text("fan.table") else {
            return ResultInfo::blocked("Active ASUS fan table unavailable");
        };
        let key = format!("fan.{fan}.mode");
        if !matches!(
            self.text(&key),
            Some("Auto (2)" | "Custom (1)" | "Reset (3)")
        ) {
            return ResultInfo::blocked("Fan control unavailable");
        }
        let mut writes = Vec::new();
        let mode = if raw == "Auto" {
            "Auto (2)"
        } else {
            let Some(points) = curve(raw) else {
                // Retry must revalidate this saved fan alongside any increase
                // it blocked, even when the original record was malformed.
                return ResultInfo::blocked(
                    "Check the eight ordered 0–100 °C points and nondecreasing 0–100% duty",
                );
            };
            for (index, (temp, duty)) in points.into_iter().enumerate() {
                let base = format!("fan.{fan}.point{}", index + 1);
                let t = format!("{base}.temp");
                let d = format!("{base}.duty");
                if self.number(&t).is_none() || self.number(&d).is_none() {
                    return ResultInfo::blocked(format!("Fan point {} unavailable", index + 1));
                }
                let pwm = (u16::from(duty) * 255 + 50) / 100;
                writes.push((t, Value::Number(temp.into())));
                writes.push((d, Value::Number(f64::from(pwm) * 100.0 / 255.0)));
            }
            "Custom (1)"
        };
        writes.push((key, Value::Text(mode.into())));
        self.commit_fan(table.to_owned(), mode, writes)
    }

    // Keep the table check at the transaction boundary. The simulator owns
    // the bank exclusively for this transaction, including mode activation.
    pub(super) fn commit_fan(
        &mut self,
        table: String,
        mode: &str,
        writes: Vec<(String, Value)>,
    ) -> ResultInfo {
        if self.text("fan.table") != Some(table.as_str()) {
            return ResultInfo::blocked("Active ASUS table changed. Retry on the current table.");
        }
        let preserved: Registers = self
            .live
            .iter()
            .filter(|(key, _)| {
                let control = key.starts_with("fan.")
                    || key.starts_with("apu.")
                    || key.starts_with("cpu.")
                    || key.as_str() == "rx.cap";
                control && !writes.iter().any(|(k, _)| k == *key)
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let result = self.commit(writes, format!("Verified {mode} on {table} table"));
        if preserved.iter().any(|(k, v)| self.live.get(k) != Some(v)) {
            return ResultInfo::mismatch("An unrelated fan or power setting changed");
        }
        result
    }

    fn brightness(&mut self, raw: &str) -> ResultInfo {
        let level = match raw {
            "Off" => 0.0,
            "Low" => 1.0,
            "Med" => 2.0,
            "High" => 3.0,
            _ => return ResultInfo::invalid("Unknown brightness"),
        };
        let (Some(max), Some(_)) = (
            self.number("keyboard.max_brightness"),
            self.number("keyboard.brightness"),
        ) else {
            return ResultInfo::blocked("Keyboard brightness or maximum unavailable");
        };
        if level > max {
            return ResultInfo::blocked(format!("Brightness exceeds current maximum {max}"));
        }
        self.commit(
            vec![("keyboard.brightness".into(), Value::Number(level))],
            "Brightness verified",
        )
    }

    fn animation(&mut self, effect: Option<&str>, speed: Option<&str>) -> ResultInfo {
        let code = |key: &str, raw: Option<&str>, options: [(&str, u8); 3]| {
            let number = self.number(key);
            options.into_iter().find_map(|(name, code)| {
                let value = f64::from(code);
                let found = raw.map_or(number == Some(value), |s| s == name);
                found.then_some(value)
            })
        };
        let Some(e) = code("keyboard.effect", effect, EFFECTS) else {
            return ResultInfo::invalid("Choose an effect to use this speed");
        };
        let Some(s) = code("keyboard.speed", speed, SPEEDS) else {
            return ResultInfo::invalid("Choose an animation speed");
        };
        let reason = format!("Temporary kbd_rgb_mode 0 {e} 0 0 0 {s}");
        let fields = [
            ("keyboard.persistence", 0.0),
            ("keyboard.effect", e),
            ("keyboard.speed", s),
        ];
        if fields.iter().any(|(key, _)| self.number(key).is_none()) {
            // The firmware command can be write-only. Do not fabricate a
            // confirmed effect or speed from the requested packet.
            return self.write_only(
                Command::Animation(e as u8, s as u8),
                &format!("{reason} · no readback"),
            );
        }
        // Capture the initial firmware packet before the first temporary
        // command. A restart can restore it even between platform polls.
        for (key, _) in fields {
            if let Some(value) = self.live.get(key) {
                self.engine
                    .initial_animation
                    .entry(key.to_owned())
                    .or_insert_with(|| value.clone());
            }
        }
        self.commit(
            fields
                .into_iter()
                .map(|(key, value)| (key.into(), Value::Number(value)))
                .collect(),
            reason,
        )
    }
}

pub(super) fn whole(raw: &str) -> Option<u64> {
    raw.bytes()
        .all(|c| c.is_ascii_digit())
        .then(|| raw.parse().ok())
        .flatten()
}

fn curve(raw: &str) -> Option<[(u8, u8); 8]> {
    let mut items = raw.strip_prefix("Custom · ")?.split(", ");
    let mut points = [(0, 0); 8];
    for point in &mut points {
        let (t, d) = items.next()?.strip_suffix('%')?.split_once("°C ")?;
        let (t, d) = (whole(t)?, whole(d)?);
        if t > 100 || d > 100 {
            return None;
        }
        *point = (t as u8, d as u8);
    }
    (items.next().is_none()
        && points
            .windows(2)
            .all(|p| p[0].0 < p[1].0 && p[0].1 <= p[1].1))
    .then_some(points)
}
