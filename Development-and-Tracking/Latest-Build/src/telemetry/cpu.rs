//! Linux CPU counters, configuration readbacks and chassis temperatures.
//! Counter baselines belong to the collector, independent of any window.
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use super::{Batch, Scan};

const CPU: &str = "/sys/devices/system/cpu";
const HWMON: &str = "/sys/class/hwmon";
const STAT: &str = "/proc/stat";
const INFO: &str = "/proc/cpuinfo";

#[derive(Default)]
pub(super) struct Cpu {
    ticks: BTreeMap<String, Ticks>,
    energy: Option<(&'static str, u64, Instant)>,
}

struct Ticks {
    busy: u64,
    idle: u64,
}

impl Ticks {
    fn parse(line: &str) -> Option<(String, Self)> {
        let mut fields = line.split_whitespace();
        let cpu = fields.next()?;
        let suffix = cpu.strip_prefix("cpu")?;
        if !suffix.is_empty() && suffix.parse::<u32>().is_err() {
            return None;
        }
        // Exclude guest and guest_nice, already included in user and nice.
        let times = fields
            .take(8)
            .map(|t| t.parse::<u64>().ok())
            .collect::<Option<Vec<_>>>()?;
        let idle = times
            .get(3)?
            .checked_add(times.get(4).copied().unwrap_or(0))?;
        let total = times.into_iter().try_fold(0_u64, u64::checked_add)?;
        Some((
            cpu.to_owned(),
            Self {
                busy: total - idle,
                idle,
            },
        ))
    }

    fn load(&self, previous: &Self) -> Option<f64> {
        let busy = self.busy.checked_sub(previous.busy)?;
        let idle = self.idle.checked_sub(previous.idle)?;
        let total = busy.checked_add(idle)?;
        (total != 0).then(|| 100. * busy as f64 / total as f64)
    }
}

// Online CPU identifiers may be sparse after an SMT or hotplug change.
fn online(scan: &Scan) -> BTreeSet<u32> {
    let mut ids = BTreeSet::new();
    if let Ok(list) = scan.read(&format!("{CPU}/online")) {
        for part in list.split(',') {
            let (start, end) = part.split_once('-').unwrap_or((part, part));
            if let (Ok(lo), Ok(hi)) = (start.parse::<u32>(), end.parse::<u32>()) {
                if hi < 8192 {
                    ids.extend(lo..=hi);
                }
            }
        }
    }
    if ids.is_empty() {
        for dir in scan.list(CPU).unwrap_or_default() {
            if let Some(i) = dir.strip_prefix("cpu").and_then(|n| n.parse::<u32>().ok()) {
                ids.insert(i);
            }
        }
    }
    ids
}

fn mhz(scan: &Scan, path: &str) -> Result<f64, String> {
    scan.integer(path).map(|khz| khz as f64 / 1_000.)
}

impl Cpu {
    pub(super) fn sample(&mut self, scan: &Scan, out: &mut Batch, now: Instant) {
        let stat = scan.read(STAT);
        let ticks: BTreeMap<_, _> = stat
            .as_deref()
            .unwrap_or_default()
            .lines()
            .filter_map(Ticks::parse)
            .collect();
        let load = |id: &str| {
            let current = ticks.get(id).ok_or_else(|| {
                stat.as_ref()
                    .err()
                    .cloned()
                    .unwrap_or_else(|| format!("No valid {id} counters"))
            })?;
            let previous = self
                .ticks
                .get(id)
                .ok_or("Waiting for a second CPU sample")?;
            current
                .load(previous)
                .ok_or_else(|| "CPU counters reset or unchanged".into())
        };
        out.number("cpu.load", "CPU load", STAT, "%", load("cpu"));

        let mut ids = online(scan);
        if ids.is_empty() {
            ids.extend(
                ticks
                    .keys()
                    .filter_map(|id| id.strip_prefix("cpu")?.parse::<u32>().ok()),
            );
        }
        let mut fastest: Option<(f64, String)> = None;
        for i in ids {
            let id = format!("cpu.core.{i}");
            let path = format!("{CPU}/cpu{i}/cpufreq/scaling_cur_freq");
            let clock = mhz(scan, &path);
            if let Ok(freq) = clock.as_ref() {
                if fastest.as_ref().is_none_or(|(best, _)| freq > best) {
                    fastest = Some((*freq, path.clone()));
                }
            }
            out.number(
                &format!("{id}.mhz"),
                &format!("CPU {i} clock"),
                &path,
                "MHz",
                clock,
            );
            out.number(
                &format!("{id}.load"),
                &format!("CPU {i} load"),
                STAT,
                "%",
                load(&format!("cpu{i}")),
            );
        }
        self.ticks = ticks;
        let (source, value) = fastest.map(|(v, path)| (path, Ok(v))).unwrap_or_else(|| {
            (
                format!("{CPU}/cpu*/cpufreq/scaling_cur_freq"),
                Err("No readable CPU clocks".into()),
            )
        });
        out.number("cpu.fastest", "Fastest core", &source, "MHz", value);
        self.package(scan, out, now);
        temperatures(scan, out);
    }

    fn package(&mut self, scan: &Scan, out: &mut Batch, now: Instant) {
        const AMD: &str = "/sys/class/powercap/amd-rapl:0";
        const INTEL: &str = "/sys/class/powercap/intel-rapl:0";
        let previous = self.energy.take();
        let mut errors = Vec::new();
        for zone in [AMD, INTEL] {
            let path = format!("{zone}/energy_uj");
            let current = match scan.integer(&path) {
                Ok(value) => value,
                Err(error) => {
                    errors.push(format!("{zone} · {error}"));
                    continue;
                }
            };
            self.energy = Some((zone, current, now));
            let watts = (|| -> Result<f64, String> {
                let (_, last, at) = previous
                    .filter(|(source, _, _)| *source == zone)
                    .ok_or("Waiting for a second package sample")?;
                let seconds = now.saturating_duration_since(at).as_secs_f64();
                if seconds == 0.0 {
                    return Err("Missing energy interval".into());
                }
                let delta = if current >= last {
                    current - last
                } else {
                    let range = scan.integer(&format!("{zone}/max_energy_range_uj"))?;
                    range
                        .checked_sub(last)
                        .and_then(|v| v.checked_add(current))
                        .ok_or("Invalid energy range")?
                };
                Ok(delta as f64 / 1_000_000. / seconds)
            })();
            out.number("cpu.package", "Native package", &path, "W", watts);
            return;
        }
        out.number(
            "cpu.package",
            "Native package",
            "/sys/class/powercap",
            "W",
            Err(errors.join(" · ")),
        );
    }

    pub(super) fn details(scan: &Scan, out: &mut Batch) {
        let info = scan.read(INFO);
        let value = |key: &str| -> Result<String, String> {
            info.as_ref()
                .map_err(Clone::clone)?
                .lines()
                .find_map(|line| {
                    let (field, value) = line.split_once(':')?;
                    (field.trim() == key).then(|| value.trim().to_owned())
                })
                .ok_or_else(|| format!("Missing {key}"))
        };
        out.text("cpu.model", "Processor", INFO, value("model name"));
        // The FA617NT has one socket. cpu cores counts physical cores per socket.
        let cores = value("cpu cores")
            .and_then(|s| s.parse::<u32>().map(f64::from).map_err(|e| e.to_string()));
        out.number("cpu.cores", "Physical cores", INFO, "", cores);
        let ids = online(scan);
        let threads = (!ids.is_empty())
            .then_some(ids.len() as f64)
            .ok_or_else(|| "Unknown online CPU count".into());
        out.number(
            "cpu.threads",
            "Online threads",
            &format!("{CPU}/online"),
            "",
            threads,
        );
        for (id, label, rel) in [
            ("cpu.online", "Online CPUs", "online"),
            ("cpu.pstate", "AMD P-state", "amd_pstate/status"),
            ("cpu.smt", "SMT", "smt/control"),
        ] {
            let path = format!("{CPU}/{rel}");
            out.text(id, label, &path, scan.read(&path));
        }
        let global = format!("{CPU}/cpufreq/boost");
        let boost = scan.integer(&global).map(|b| b as f64);
        out.number("cpu.boost", "Global boost", &global, "", boost.clone());
        let mut rankings = Vec::new();
        for i in ids {
            let base = format!("{CPU}/cpu{i}/cpufreq");
            let id = format!("cpu.core.{i}");
            for (key, label, file) in [
                ("driver", "driver", "scaling_driver"),
                ("governor", "governor", "scaling_governor"),
                ("governors", "governors", "scaling_available_governors"),
                ("epp", "EPP", "energy_performance_preference"),
                (
                    "preferences",
                    "EPP choices",
                    "energy_performance_available_preferences",
                ),
            ] {
                let path = format!("{base}/{file}");
                out.text(
                    &format!("{id}.{key}"),
                    &format!("CPU {i} {label}"),
                    &path,
                    scan.read(&path),
                );
            }
            for (key, label, file) in [
                ("min", "floor", "scaling_min_freq"),
                ("max", "ceiling", "scaling_max_freq"),
                ("min_supported", "minimum", "cpuinfo_min_freq"),
                ("max_supported", "maximum", "cpuinfo_max_freq"),
            ] {
                let path = format!("{base}/{file}");
                out.number(
                    &format!("{id}.{key}"),
                    &format!("CPU {i} {label}"),
                    &path,
                    "MHz",
                    mhz(scan, &path),
                );
            }
            let path = format!("{base}/boost");
            let (source, state) = match scan.integer(&path) {
                Ok(b) => (&path, Ok(b as f64)),
                Err(_) if boost.is_ok() => (&global, boost.clone()),
                Err(err) => (&path, Err(err)),
            };
            out.number(
                &format!("{id}.boost"),
                &format!("CPU {i} boost"),
                source,
                "",
                state,
            );
            let path = format!("{base}/amd_pstate_prefcore_ranking");
            let rank = scan.integer(&path);
            rankings.push((i, path, rank));
        }
        let best = rankings
            .iter()
            .filter_map(|(_, _, v)| v.as_ref().ok())
            .max()
            .copied();
        for (i, path, rank) in rankings {
            let preferred = rank.as_ref().map_err(Clone::clone).map(|&r| {
                if Some(r) == best && r > 0 {
                    "Yes"
                } else {
                    "No"
                }
                .to_owned()
            });
            out.number(
                &format!("cpu.core.{i}.ranking"),
                &format!("CPU {i} rank"),
                &path,
                "",
                rank.map(|r| r as f64),
            );
            out.text(
                &format!("cpu.core.{i}.preferred"),
                &format!("CPU {i} preferred"),
                &path,
                preferred,
            );
        }
    }
}

fn temperatures(scan: &Scan, out: &mut Batch) {
    let mut tctl = None;
    for dir in scan.list(HWMON).unwrap_or_default() {
        let base = format!("{HWMON}/{dir}");
        let Ok(name) = scan.read(&format!("{base}/name")) else {
            continue;
        };
        // GPU telemetry is collected exclusively by PCI identity in the GPU reader.
        if matches!(name.as_str(), "amdgpu" | "coretemp" | "zenpower") {
            continue;
        }
        for file in scan.list(&base).unwrap_or_default() {
            let Some(channel) = file
                .strip_suffix("_input")
                .filter(|f| f.starts_with("temp"))
            else {
                continue;
            };
            let path = format!("{base}/{file}");
            let label = scan
                .read(&format!("{base}/{channel}_label"))
                .unwrap_or_else(|_| channel.to_owned());
            if name == "k10temp" {
                if label.eq_ignore_ascii_case("Tctl") {
                    tctl = Some(path);
                }
            } else {
                out.number(
                    &format!("aux.{dir}.{channel}"),
                    &format!("{name} {label} ({dir})"),
                    &path,
                    "°C",
                    scan.number(&path).map(|v| v / 1000.),
                );
            }
        }
    }
    if let Some(path) = tctl {
        out.number(
            "cpu.tctl",
            "CPU Tctl",
            &path,
            "°C",
            scan.number(&path).map(|v| v / 1000.),
        );
    } else {
        out.number(
            "cpu.tctl",
            "CPU Tctl",
            HWMON,
            "°C",
            Err("No k10temp channel labeled Tctl".into()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::Value;
    use super::*;
    use std::time::Duration;

    fn number(batch: &Batch, key: &str, expected: f64) {
        assert_eq!(
            batch.get(key).unwrap().value,
            Ok(Value::Number(expected)),
            "{key}"
        );
    }

    #[test]
    fn deltas_exclude_guest_and_iowait_and_survive_energy_wrap() {
        let mut cpu = Cpu::default();
        let now = Instant::now();
        let mut first = Batch::default();
        cpu.sample(
            &Scan::fixture(&[
                (STAT, "cpu 10 0 0 10 0 0 0 0 3 0\ncpu0 10 0 0 10"),
                ("/sys/class/powercap/amd-rapl:0/energy_uj", "98000000"),
            ]),
            &mut first,
            now,
        );
        assert!(first.get("cpu.load").unwrap().value.is_err());
        assert!(first.get("cpu.package").unwrap().value.is_err());

        let mut second = Batch::default();
        cpu.sample(
            &Scan::fixture(&[
                (STAT, "cpu 15 0 0 12 3 0 0 0 6 0\ncpu0 10 0 0 20"),
                ("/sys/class/powercap/amd-rapl:0/energy_uj", "3000000"),
                (
                    "/sys/class/powercap/amd-rapl:0/max_energy_range_uj",
                    "100000000",
                ),
            ]),
            &mut second,
            now + Duration::from_millis(500),
        );
        number(&second, "cpu.load", 50.);
        number(&second, "cpu.core.0.load", 0.);
        number(&second, "cpu.package", 10.);

        // Switching counter sources must never produce a synthetic delta.
        let mut third = Batch::default();
        cpu.sample(
            &Scan::fixture(&[
                (STAT, "cpu 1 0 0 1"),
                ("/sys/class/powercap/intel-rapl:0/energy_uj", "43000000"),
            ]),
            &mut third,
            now + Duration::from_secs(1),
        );
        assert!(third.get("cpu.load").unwrap().value.is_err());
        assert!(third.get("cpu.package").unwrap().value.is_err());
    }

    #[test]
    fn temperatures_are_labeled_and_sparse_clocks_survive_missing_load() {
        let scan = Scan::fixture(&[
            ("/sys/class/hwmon/hwmon7/name", "k10temp"),
            ("/sys/class/hwmon/hwmon7/temp1_label", "Tdie"),
            ("/sys/class/hwmon/hwmon7/temp1_input", "76000"),
            ("/sys/class/hwmon/hwmon7/temp2_label", "Tctl"),
            ("/sys/class/hwmon/hwmon7/temp2_input", "48250"),
            ("/sys/class/hwmon/hwmon4/name", "amdgpu"),
            ("/sys/class/hwmon/hwmon4/temp1_input", "37000"),
            ("/sys/class/hwmon/hwmon3/name", "nvme"),
            ("/sys/class/hwmon/hwmon3/temp1_input", "41000"),
            ("/sys/devices/system/cpu/online", "0-1,3"),
            (
                "/sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq",
                "1200000",
            ),
            (
                "/sys/devices/system/cpu/cpu3/cpufreq/scaling_cur_freq",
                "4466500",
            ),
        ]);
        let mut out = Batch::default();
        Cpu::default().sample(&scan, &mut out, Instant::now());
        number(&out, "cpu.tctl", 48.25);
        number(&out, "aux.hwmon3.temp1", 41.);
        assert!(out.get("aux.hwmon4.temp1").is_none());
        number(&out, "cpu.fastest", 4466.5);
        assert!(out.get("cpu.load").unwrap().value.is_err());
        assert!(out.get("cpu.core.1.mhz").unwrap().value.is_err());
        assert!(out.get("cpu.core.2.mhz").is_none());
    }

    #[test]
    fn configured_limits_and_hardware_bounds_are_independent() {
        let scan = Scan::fixture(&[
            (INFO, "model name : Example CPU\ncpu cores : 2"),
            ("/sys/devices/system/cpu/online", "0-1"),
            ("/sys/devices/system/cpu/cpufreq/boost", "1"),
            ("/sys/devices/system/cpu/cpu0/cpufreq/boost", "0"),
            (
                "/sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq",
                "3200000",
            ),
            (
                "/sys/devices/system/cpu/cpu0/cpufreq/amd_pstate_prefcore_ranking",
                "166",
            ),
            (
                "/sys/devices/system/cpu/cpu1/cpufreq/amd_pstate_prefcore_ranking",
                "192",
            ),
        ]);
        let mut out = Batch::default();
        Cpu::details(&scan, &mut out);
        number(&out, "cpu.cores", 2.);
        number(&out, "cpu.threads", 2.);
        number(&out, "cpu.core.0.boost", 0.);
        number(&out, "cpu.core.1.boost", 1.);
        number(&out, "cpu.core.0.max", 3200.);
        assert!(out.get("cpu.core.0.max_supported").unwrap().value.is_err());
        assert_eq!(
            out.get("cpu.core.1.preferred").unwrap().value,
            Ok(Value::Text("Yes".into()))
        );
    }
}
