//! CPU policy changes are explicit per-field edits. RyzenAdj requests use
//! their own exact native units and compare limits, never live utilization.
use super::*;
use devices::{Cooling, whole};

const GOV: &str = "CPU · Governor";
const EPP: &str = "CPU · EPP";
const BOOST: &str = "CPU · Core boost";
const SMT: &str = "CPU · SMT";
const FLOOR: &str = "CPU · Frequency floor (MHz)";
const CEILING: &str = "CPU · Frequency ceiling (MHz)";
const MODE: &str = "RyzenAdj · Performance mode";

pub const RYZEN: [(&str, &str); 15] = [
    ("STAPM (W)", "apu.stapm.limit"),
    ("PPT fast (W)", "apu.fast.limit"),
    ("PPT slow (W)", "apu.slow.limit"),
    ("APU slow (W)", "apu.apu.limit"),
    ("Skin control power (W)", "apu.stt_min"),
    ("STAPM time (s)", "apu.stapm_time"),
    ("Slow time (s)", "apu.slow_time"),
    ("Core temperature (°C)", "apu.core.limit"),
    ("APU skin (°C)", "apu.skin_apu.limit"),
    ("dGPU skin (°C)", "apu.skin_dgpu.limit"),
    ("CPU sustained · TDC (A)", "apu.tdc_vdd.limit"),
    ("SoC sustained · TDC (A)", "apu.tdc_soc.limit"),
    ("CPU peak · EDC (A)", "apu.edc_vdd.limit"),
    ("SoC peak · EDC (A)", "apu.edc_soc.limit"),
    ("PROCHOT recovery (raw)", ""),
];

impl Batch<'_> {
    pub(super) fn processor(
        &mut self,
        settings: &mut Settings,
        report: &mut Report,
        cooling: &Cooling,
    ) {
        if settings.keys().any(|k| k.starts_with("CPU · ")) {
            self.cpu(settings, report, cooling.cpu_failed);
        }
        if let Some(mode) = settings.remove(MODE) {
            let result = match mode.as_str() {
                "Max performance" if cooling.cpu_failed => {
                    ResultInfo::invalid("CPU fan update required before Max performance")
                }
                "Power saving" | "Max performance" => self.write_only(
                    Command::Behavior(&mode),
                    "RyzenAdj behavior sent · no readback",
                ),
                _ => ResultInfo::invalid("Unknown RyzenAdj performance mode"),
            };
            report.add(MODE, &mode, &result);
        }
        for (label, source) in RYZEN {
            let key = format!("RyzenAdj · {label}");
            if let Some(raw) = settings.remove(&key) {
                let milli = label.ends_with("(W)") || label.ends_with("(A)");
                let result = self.ryzen(source, &raw, milli, cooling);
                report.add(&key, &raw, &result);
            }
        }
    }

    fn ryzen(&mut self, source: &str, raw: &str, milli: bool, cooling: &Cooling) -> ResultInfo {
        let Some(n) = native(raw, milli) else {
            return ResultInfo::invalid("Invalid precision or outside RyzenAdj command range");
        };
        if source.is_empty() {
            return self.write_only(Command::Prochot(n), "PROCHOT recovery sent · no readback");
        }
        let Some(current) = self.number(source) else {
            return ResultInfo::blocked(format!("{source} unavailable"));
        };
        let value = if milli {
            f64::from(n) / 1000.0
        } else {
            f64::from(n)
        };
        if value > current {
            if source == "apu.skin_dgpu.limit" {
                if cooling.gpu_failed {
                    return ResultInfo::blocked(
                        "GPU fan update required before raising the target",
                    );
                }
            } else if cooling.cpu_failed {
                return ResultInfo::blocked("CPU fan update required before increasing the limit");
            }
        }
        self.commit(
            vec![(source.into(), Value::Number(value))],
            format!("Verified {source} = {value}"),
        )
    }

    fn cpu(&mut self, settings: &mut Settings, report: &mut Report, failed: bool) {
        let cores: Vec<_> = self
            .live
            .keys()
            .filter_map(|key| {
                let id = key.strip_suffix(".driver")?;
                id.strip_prefix("cpu.core.")?.parse::<u32>().ok()?;
                Some(id.to_owned())
            })
            .collect();
        let ready = !cores.is_empty() && self.number("cpu.threads") == Some(cores.len() as f64);
        let mut gov_failed = false;
        for key in [GOV, EPP, BOOST] {
            let Some(raw) = settings.remove(key) else {
                continue;
            };
            let result = if !ready {
                ResultInfo::blocked("Online CPU policy data incomplete")
            } else if key == EPP && gov_failed {
                ResultInfo::blocked("Governor change was unsuccessful")
            } else {
                self.policy(&cores, key, &raw, failed)
            };
            if key == GOV {
                gov_failed = !result.verified();
            }
            report.add(key, &raw, &result);
        }
        let lo = settings.remove(FLOOR);
        let hi = settings.remove(CEILING);
        if lo.is_some() || hi.is_some() {
            let result = if ready {
                self.frequencies(&cores, lo.as_deref(), hi.as_deref(), failed)
            } else {
                ResultInfo::blocked("Online CPU policy data incomplete")
            };
            for (key, value) in [(FLOOR, lo), (CEILING, hi)] {
                if let Some(raw) = value {
                    report.add(key, &raw, &result);
                }
            }
        }
        if let Some(raw) = settings.remove(SMT) {
            let result = if !matches!(raw.as_str(), "On" | "Off") {
                ResultInfo::invalid("Unknown SMT state")
            } else if !matches!(self.text("cpu.smt"), Some("on" | "off")) {
                ResultInfo::blocked("SMT unavailable")
            } else {
                self.commit(
                    vec![("cpu.smt".into(), Value::Text(raw.to_ascii_lowercase()))],
                    "SMT verified",
                )
            };
            report.add(SMT, &raw, &result);
        }
    }

    fn policy(&mut self, cores: &[String], key: &str, raw: &str, failed: bool) -> ResultInfo {
        let (field, value, raise) = match key {
            GOV if matches!(raw, "powersave" | "performance") => {
                ("governor", Value::Text(raw.into()), raw == "performance")
            }
            BOOST if matches!(raw, "Off" | "On") => (
                "boost",
                Value::Number(if raw == "On" { 1.0 } else { 0.0 }),
                raw == "On",
            ),
            EPP => {
                if cores
                    .iter()
                    .any(|id| self.text(&format!("{id}.governor")) != Some("powersave"))
                {
                    return ResultInfo::blocked("EPP requires Powersave on all online CPUs");
                }
                let value = if matches!(
                    raw,
                    "default" | "performance" | "balance_performance" | "balance_power" | "power"
                ) {
                    raw.to_owned()
                } else if let Some(n) = raw
                    .strip_prefix("Custom ")
                    .and_then(|s| whole(s.trim()))
                    .filter(|&n| n <= 255)
                {
                    n.to_string()
                } else {
                    return ResultInfo::invalid("Expected an EPP preset or a value from 0 to 255");
                };
                ("epp", Value::Text(value), false)
            }
            _ => return ResultInfo::invalid("Unknown CPU setting"),
        };
        let mut writes = Vec::new();
        for id in cores {
            let path = format!("{id}.{field}");
            let Some(current) = self.live.get(&path) else {
                return ResultInfo::blocked(format!("{path} unavailable"));
            };
            if failed && raise && current != &value {
                return ResultInfo::blocked("CPU fan update required");
            }
            writes.push((path, value.clone()));
        }
        if key == BOOST && self.number("cpu.boost").is_some() {
            writes.push(("cpu.boost".into(), value));
        }
        self.commit(writes, format!("Verified on {} online CPUs", cores.len()))
    }

    fn frequencies(
        &mut self,
        cores: &[String],
        floor: Option<&str>,
        ceiling: Option<&str>,
        failed: bool,
    ) -> ResultInfo {
        let mut writes = Vec::new();
        for id in cores {
            let read = |field: &str| self.number(&format!("{id}.{field}"));
            let (Some(min), Some(max), Some(lo), Some(hi)) = (
                read("min_supported"),
                read("max_supported"),
                read("min"),
                read("max"),
            ) else {
                return ResultInfo::blocked(format!("Missing frequency limits on {id}"));
            };
            if min <= 0.0 || max > u32::MAX as f64 || min.ceil() >= max.floor() {
                return ResultInfo::blocked(format!("Invalid driver range on {id}"));
            }
            let parse = |raw: Option<&str>, live: f64| -> Option<f64> {
                match raw {
                    Some(s) => whole(s).map(|n| n as f64),
                    None => Some(live),
                }
            };
            let (Some(next_lo), Some(next_hi)) = (parse(floor, lo), parse(ceiling, hi)) else {
                return ResultInfo::invalid("Enter positive whole MHz");
            };
            if !(min..=max).contains(&next_lo) || !(next_lo..=max).contains(&next_hi) {
                return ResultInfo::blocked(format!(
                    "Check floor and ceiling against {min}–{max} MHz on {id}"
                ));
            }
            if failed && (next_lo > lo || next_hi > hi) {
                return ResultInfo::blocked("CPU fan update required before increasing frequency");
            }
            let mut pair = [("min", floor, next_lo), ("max", ceiling, next_hi)];
            if next_lo > hi {
                pair.swap(0, 1);
            }
            for (field, requested, n) in pair {
                if requested.is_some() {
                    writes.push((format!("{id}.{field}"), Value::Number(n)));
                }
            }
        }
        self.commit(writes, format!("Verified on {} online CPUs", cores.len()))
    }
}

// Never round into an accepted command. u32::MAX is RyzenAdj's unset sentinel.
pub fn native(raw: &str, milli: bool) -> Option<u32> {
    let raw = raw.trim();
    let (integer, decimal) = raw.split_once('.').unwrap_or((raw, ""));
    if integer.is_empty() && decimal.is_empty()
        || !integer
            .bytes()
            .chain(decimal.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let fraction = decimal.trim_end_matches('0');
    let digits = if milli && fraction.len() <= 3 {
        format!("{integer}{fraction:0<3}")
    } else if !milli && fraction.is_empty() {
        if integer.is_empty() {
            "0".into()
        } else {
            integer.to_owned()
        }
    } else {
        return None;
    };
    digits.parse::<u32>().ok().filter(|&n| n < u32::MAX)
}
