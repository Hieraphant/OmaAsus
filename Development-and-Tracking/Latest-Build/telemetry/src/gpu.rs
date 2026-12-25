//! FA617NT GPU data. Identify each adapter by PCI address.
use super::{Batch, DGPU, IGPU, Scan};

const UW_PER_W: u64 = 1_000_000;
const BYTES_PER_GIB: f64 = 1_073_741_824.0;

struct Card<'a> {
    scan: &'a Scan,
    id: &'static str,
    name: &'static str,
    pci: &'static str,
    status: Result<String, String>,
}

impl<'a> Card<'a> {
    fn both(scan: &'a Scan) -> [Self; 2] {
        [("igpu", "Radeon 680M", IGPU), ("rx", "RX 7700S", DGPU)].map(|(id, name, pci)| Self {
            scan,
            id,
            name,
            pci,
            status: scan.read(&format!("{pci}/power/runtime_status")),
        })
    }

    // Check power state before opening driver attributes that could wake the card.
    fn active(&self) -> Result<(), String> {
        match &self.status {
            Ok(s) if s == "active" => Ok(()),
            Ok(s) => Err(format!("GPU runtime status is {s}")),
            Err(e) => Err(e.clone()),
        }
    }

    fn monitor(&self) -> Result<String, String> {
        self.active()?;
        let root = format!("{}/hwmon", self.pci);
        let mut dirs = self
            .scan
            .list(&root)?
            .into_iter()
            .filter(|n| n.starts_with("hwmon"))
            .map(|n| format!("{root}/{n}"))
            .filter(|p| self.scan.read(&format!("{p}/name")).as_deref() == Ok("amdgpu"));
        let dir = dirs.next().ok_or("No amdgpu hwmon under this PCI device")?;
        if dirs.next().is_some() {
            return Err("Ambiguous amdgpu hwmon directories".into());
        }
        Ok(dir)
    }

    fn key(&self, key: &str) -> String {
        format!("{}.{key}", self.id)
    }

    fn label(&self, label: &str) -> String {
        format!("{} · {label}", self.name)
    }

    fn text(&self, out: &mut Batch, key: &str, label: &str, file: &str) {
        let path = format!("{}/{file}", self.pci);
        let result = self.active().and_then(|_| self.scan.read(&path));
        out.text(&self.key(key), &self.label(label), &path, result);
    }

    fn activity(&self, out: &mut Batch, key: &str, label: &str, file: &str) {
        let path = format!("{}/{file}", self.pci);
        let result = self
            .active()
            .and_then(|_| self.scan.read(&path))
            .and_then(|s| {
                s.strip_suffix('%')
                    .unwrap_or(&s)
                    .trim()
                    .parse::<u8>()
                    .ok()
                    .filter(|v| *v <= 100)
                    .map(f64::from)
                    .ok_or_else(|| format!("Invalid percentage {s}"))
            });
        out.number(&self.key(key), &self.label(label), &path, "%", result);
    }

    fn memory(&self, out: &mut Batch, key: &str, label: &str) {
        let path = format!("{}/mem_info_{key}", self.pci);
        let bytes = self.active().and_then(|_| self.scan.integer(&path));
        out.number(
            &self.key(key),
            &self.label(label),
            &path,
            "GiB",
            bytes.map(|b| b as f64 / BYTES_PER_GIB),
        );
    }

    fn temperatures(&self, out: &mut Batch, thresholds: bool) {
        let monitor = self.monitor();
        let labels = monitor.as_ref().map_err(Clone::clone).and_then(|dir| {
            let mut labels = Vec::new();
            for file in self.scan.list(dir)? {
                let Some(stem) = file.strip_suffix("_label") else {
                    continue;
                };
                if stem
                    .strip_prefix("temp")
                    .and_then(|n| n.parse::<u32>().ok())
                    .is_none()
                {
                    continue;
                }
                if let Ok(label) = self.scan.read(&format!("{dir}/{file}")) {
                    labels.push((label, format!("{dir}/{stem}")));
                }
            }
            Ok::<_, String>(labels)
        });
        let fields: &[(&str, &str)] = if thresholds {
            &[
                ("crit", "critical"),
                ("crit_hyst", "hysteresis"),
                ("emergency", "emergency"),
            ]
        } else {
            &[("input", "temperature")]
        };
        for (key, label) in [("edge", "Edge"), ("junction", "Hotspot"), ("mem", "VRAM")] {
            if self.pci == IGPU && key != "edge" {
                continue;
            }
            let channel = labels.as_ref().map_err(Clone::clone).and_then(|labels| {
                let mut matches = labels.iter().filter(|(n, _)| n.eq_ignore_ascii_case(key));
                match (matches.next(), matches.next()) {
                    (Some((_, path)), None) => Ok(path),
                    _ => Err(format!("Missing or ambiguous {key} channel")),
                }
            });
            for &(suffix, desc) in fields {
                let id = if thresholds {
                    format!("{key}.{suffix}")
                } else {
                    key.to_owned()
                };
                let path = match &channel {
                    Ok(stem) => format!("{stem}_{suffix}"),
                    Err(_) => format!("{}/hwmon/hwmon*/temp*_{suffix} ({key})", self.pci),
                };
                let value = channel.clone().and_then(|_| self.scan.number(&path));
                // The driver uses -273150 as a hysteresis sentinel. Preserve
                // the raw diagnostic instead of inventing a physical threshold.
                let raw = suffix == "crit_hyst" && value == Ok(-273150.0);
                out.number(
                    &self.key(&id),
                    &self.label(&format!("{label} {desc}")),
                    &path,
                    if raw { "m°C (raw)" } else { "°C" },
                    value.map(|v| if raw { v } else { v / 1000.0 }),
                );
            }
        }
    }

    fn sensors(&self, out: &mut Batch) {
        let monitor = self.monitor();
        let missing = format!("{}/hwmon/hwmon*", self.pci);
        let root = monitor.as_ref().unwrap_or(&missing);
        let read = |file: &str| {
            monitor
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|_| self.scan.integer(&format!("{root}/{file}")))
        };
        let label = |channel: &str| {
            monitor
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|_| self.scan.read(&format!("{root}/{channel}_label")))
        };

        let rx = self.pci == DGPU;
        let channels = [
            ("freq1", "sclk", "Core clock", "MHz", 1e6),
            (
                "in0",
                "vddgfx",
                if rx {
                    "Core voltage"
                } else {
                    "Shared CPU / 680M voltage"
                },
                "V",
                1e3,
            ),
            if rx {
                ("freq2", "mclk", "Memory clock", "MHz", 1e6)
            } else {
                ("in1", "vddnb", "SoC voltage", "V", 1e3)
            },
        ];
        for (channel, expected, name, unit, divisor) in channels {
            let file = format!("{channel}_input");
            let value = label(channel).and_then(|actual| {
                if actual.eq_ignore_ascii_case(expected) {
                    read(&file)
                } else {
                    Err(format!("Expected {expected}, found {actual}"))
                }
            });
            out.number(
                &self.key(expected),
                &self.label(name),
                &format!("{root}/{file}"),
                unit,
                value.map(|v| v as f64 / divisor),
            );
        }

        let ppt = label("power1");
        out.text(
            &self.key("power_label"),
            &self.label("Power sensor"),
            &format!("{root}/power1_label"),
            ppt.clone(),
        );
        let verified = match &ppt {
            Ok(label) if label == "PPT" => Ok(()),
            Ok(other) => Err(format!("Expected PPT, found {other}")),
            Err(e) => Err(format!("Cannot verify PPT · {e}")),
        };
        let mut watts = |key: &str, name: &str, file: &str, raw: Result<u64, String>| {
            let mut name = self.label(name);
            if rx && verified.is_err() && key.starts_with("cap") {
                name.push_str(" · raw, unverified");
            }
            out.number(
                &self.key(key),
                &name,
                &format!("{root}/{file}"),
                "W",
                raw.map(|v| v as f64 / UW_PER_W as f64),
            );
        };
        if rx {
            // Keep acquisition independent of the label. An unidentified channel
            // must never supply RX draw or an actionable cap range. Preserve the
            // direct cap readings for diagnostics even if verification fails.
            let average = read("power1_average");
            watts(
                "power",
                "Average draw",
                "power1_average",
                verified.clone().and(average),
            );
            watts("cap", "Current cap", "power1_cap", read("power1_cap"));
            watts(
                "cap_default",
                "Default cap",
                "power1_cap_default",
                read("power1_cap_default"),
            );
            // Read both bounds independently before validating. Never infer either from the cap.
            let min = read("power1_cap_min");
            let max = read("power1_cap_max");
            watts("cap_min", "Minimum cap", "power1_cap_min", min.clone());
            watts("cap_max", "Maximum cap", "power1_cap_max", max.clone());
            out.text(
                "rx.cap_range",
                "RX 7700S · Whole watt range",
                &format!("{root}/power1_cap_{{min,max}}"),
                verified
                    .and(min)
                    .and_then(|lo| max.and_then(|hi| whole_watts(lo, hi))),
            );
        } else {
            let package = |file: &str| match &ppt {
                Ok(sensor) if sensor.eq_ignore_ascii_case("ppt") => read(file),
                Ok(other) => Err(format!("Unexpected package power channel {other}")),
                Err(e) => Err(e.clone()),
            };
            watts(
                "power",
                "APU package input",
                "power1_input",
                package("power1_input"),
            );
            watts(
                "power_average",
                "APU package average",
                "power1_average",
                package("power1_average"),
            );
        }
    }
}

fn whole_watts(min: u64, max: u64) -> Result<String, String> {
    if min > max {
        return Err("Inverted cap bounds".into());
    }
    let first = min.div_ceil(UW_PER_W);
    let last = max / UW_PER_W;
    if first > last {
        return Err("No whole watt fits both bounds".into());
    }
    Ok(format!("{first}–{last} W"))
}

pub(super) fn sample(scan: &Scan, out: &mut Batch) {
    for card in Card::both(scan) {
        out.text(
            &card.key("identity"),
            card.name,
            card.pci,
            Ok(card.pci.rsplit('/').next().unwrap_or(card.pci).into()),
        );
        out.text(
            &card.key("status"),
            &card.label("Runtime"),
            &format!("{}/power/runtime_status", card.pci),
            card.status.clone(),
        );
        card.activity(out, "busy", "Load", "gpu_busy_percent");
        card.memory(out, "vram_used", "VRAM used");
        card.temperatures(out, false);
        card.sensors(out);
    }
}

pub(super) fn details(scan: &Scan, out: &mut Batch) {
    for card in Card::both(scan) {
        card.text(
            out,
            "mode",
            "Performance mode",
            "power_dpm_force_performance_level",
        );
        card.activity(out, "vcn_busy", "Video load", "vcn_busy_percent");
        for (file, label) in [
            ("d3cold_allowed", "D3cold permission"),
            ("current_link_speed", "PCIe speed"),
            ("current_link_width", "PCIe width"),
            ("max_link_speed", "Maximum PCIe speed"),
            ("max_link_width", "Maximum PCIe width"),
        ] {
            card.text(out, file, label, file);
        }
        for (key, label) in [
            ("gtt_total", "GTT total"),
            ("gtt_used", "GTT used"),
            ("vis_vram_total", "Visible VRAM total"),
            ("vis_vram_used", "Visible VRAM used"),
            ("vram_total", "VRAM total"),
        ] {
            card.memory(out, key, label);
        }
        // Preserve driver rows and '*' markers. A DPM state is not a measured clock.
        for clock in ["sclk", "mclk", "socclk", "fclk", "dclk", "vclk"] {
            let file = format!("pp_dpm_{clock}");
            card.text(
                out,
                &file,
                &format!("{} states", clock.to_uppercase()),
                &file,
            );
        }
        if card.pci == IGPU {
            card.text(
                out,
                "pp_od_clk_voltage",
                "Clock and voltage table",
                "pp_od_clk_voltage",
            );
        } else {
            card.activity(out, "mem_busy", "Memory load", "mem_busy_percent");
            card.text(out, "vram_vendor", "VRAM vendor", "mem_info_vram_vendor");
            card.activity(
                out,
                "smartshift_apu",
                "SmartShift toward APU",
                "smartshift_apu_power",
            );
            card.activity(
                out,
                "smartshift_dgpu",
                "SmartShift toward RX",
                "smartshift_dgpu_power",
            );
            card.temperatures(out, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Value::{Number, Text};
    use super::*;

    fn capture(files: &[(&str, &str)]) -> Batch {
        let files: Vec<_> = files
            .iter()
            .map(|&(key, value)| {
                let (gpu, file) = key.split_once('/').unwrap();
                let pci = match gpu {
                    "rx" => DGPU,
                    "igpu" => IGPU,
                    _ => panic!("bad fixture"),
                };
                (format!("{pci}/{file}"), value)
            })
            .collect();
        let entries: Vec<_> = files.iter().map(|(path, s)| (path.as_str(), *s)).collect();
        let scan = Scan::fixture(&entries);
        let mut out = Batch::default();
        sample(&scan, &mut out);
        details(&scan, &mut out);
        out
    }

    #[test]
    fn cap_bounds_track_each_snapshot_and_cannot_be_reconstructed() {
        for (lo, hi, first, last) in [
            ("100000000", "120000000", 100.0, 120.0),
            ("80250000", "110500000", 80.25, 110.5),
        ] {
            let out = capture(&[
                ("rx/power/runtime_status", "active"),
                ("rx/hwmon/hwmon7/name", "amdgpu"),
                ("rx/hwmon/hwmon7/power1_label", "PPT"),
                ("rx/hwmon/hwmon7/power1_cap_min", lo),
                ("rx/hwmon/hwmon7/power1_cap_max", hi),
                ("rx/hwmon/hwmon7/power1_cap", "105000000"),
                ("rx/hwmon/hwmon7/power1_average", "7000000"),
            ]);
            assert_eq!(out.get("rx.cap_min").unwrap().value, Ok(Number(first)));
            assert_eq!(out.get("rx.cap_max").unwrap().value, Ok(Number(last)));
            assert_eq!(out.get("rx.cap").unwrap().value, Ok(Number(105.0)));
            assert_eq!(out.get("rx.power").unwrap().value, Ok(Number(7.0)));
        }
        let out = capture(&[
            ("rx/power/runtime_status", "active"),
            ("rx/hwmon/hwmon4/name", "amdgpu"),
            ("rx/hwmon/hwmon4/power1_label", "PPT"),
            ("rx/hwmon/hwmon4/power1_cap_default", "120000000"),
            ("rx/hwmon/hwmon4/power1_cap", "110000000"),
            ("rx/hwmon/hwmon4/power1_cap_min", "90000000"),
            ("rx/hwmon/hwmon5/name", "different"),
            ("rx/hwmon/hwmon5/power1_cap_max", "180000000"),
            ("rx/power_dpm_force_performance_level", "auto"),
        ]);
        assert!(out.get("rx.cap_max").unwrap().value.is_err());
        assert!(out.get("rx.cap_range").unwrap().value.is_err());
        assert_eq!(out.get("rx.cap_min").unwrap().value, Ok(Number(90.0)));
        assert_eq!(out.get("rx.mode").unwrap().value, Ok(Text("auto".into())));
        assert!(whole_watts(90_000_000, 89_000_000).is_err());
        assert!(whole_watts(80_250_000, 80_500_000).is_err());
        assert_eq!(whole_watts(80_250_000, 110_500_000).unwrap(), "81–110 W");
    }

    #[test]
    fn unidentified_power_preserves_direct_cap_reads_but_disables_draw_and_range() {
        for label in [None, Some("SoC"), Some("PPT")] {
            let root = format!("{DGPU}/hwmon/hwmon7");
            let mut entries = vec![
                (format!("{DGPU}/power/runtime_status"), "active"),
                (format!("{root}/name"), "amdgpu"),
                (format!("{root}/power1_average"), "10000000"),
                (format!("{root}/power1_cap"), "111000000"),
                (format!("{root}/power1_cap_min"), "93500000"),
                (format!("{root}/power1_cap_max"), "128750000"),
            ];
            if let Some(label) = label {
                entries.push((format!("{root}/power1_label"), label));
            }
            let files: Vec<_> = entries.iter().map(|(k, v)| (k.as_str(), *v)).collect();
            let scan = Scan::fixture(&files);
            let mut out = Batch::default();
            sample(&scan, &mut out);
            for suffix in ["average", "cap", "cap_min", "cap_max", "label"] {
                assert_eq!(scan.calls(&format!("{root}/power1_{suffix}")), 1);
            }
            assert_eq!(out.get("rx.cap").unwrap().numeric(), Some(111.));
            assert_eq!(out.get("rx.cap_min").unwrap().numeric(), Some(93.5));
            assert_eq!(out.get("rx.cap_max").unwrap().numeric(), Some(128.75));
            let ok = label == Some("PPT");
            assert_eq!(out.get("rx.power").unwrap().value.is_ok(), ok);
            assert_eq!(out.get("rx.cap_range").unwrap().value.is_ok(), ok);
        }
    }

    #[test]
    fn pci_identity_survives_sleep_and_keeps_zero_distinct_from_missing() {
        let out = capture(&[
            ("rx/power/runtime_status", "suspended"),
            ("rx/gpu_busy_percent", "42"),
            ("rx/hwmon/hwmon5/name", "amdgpu"),
            ("rx/hwmon/hwmon5/power1_cap_max", "120000000"),
            ("igpu/power/runtime_status", "active"),
            ("igpu/gpu_busy_percent", "0"),
            ("igpu/hwmon/hwmon9/name", "amdgpu"),
            ("igpu/hwmon/hwmon9/power1_label", "PPT"),
            ("igpu/hwmon/hwmon9/power1_input", "28379000"),
            ("igpu/hwmon/hwmon9/in0_label", "vddgfx"),
            ("igpu/hwmon/hwmon9/in0_input", "1449"),
        ]);
        assert!(out.get("rx.busy").unwrap().value.is_err());
        assert!(out.get("rx.cap_max").unwrap().value.is_err());
        assert_eq!(
            out.get("rx.identity").unwrap().value,
            Ok(Text("0000:03:00.0".into()))
        );
        assert_eq!(out.get("igpu.busy").unwrap().value, Ok(Number(0.0)));
        assert_eq!(out.get("igpu.power").unwrap().value, Ok(Number(28.379)));
        assert_eq!(out.get("igpu.vddgfx").unwrap().value, Ok(Number(1.449)));
    }

    #[test]
    fn labels_select_thermal_channels_and_tables_never_fill_missing_clocks() {
        let out = capture(&[
            ("rx/power/runtime_status", "active"),
            ("rx/hwmon/hwmon6/name", "amdgpu"),
            ("rx/hwmon/hwmon6/temp1_label", "junction"),
            ("rx/hwmon/hwmon6/temp1_input", "61600"),
            ("rx/hwmon/hwmon6/temp2_label", "edge"),
            ("rx/hwmon/hwmon6/temp2_input", "43000"),
            ("rx/hwmon/hwmon6/temp2_crit_hyst", "-273150"),
            ("rx/hwmon/hwmon6/freq1_label", "sclk"),
            ("rx/hwmon/hwmon6/freq2_label", "mclk"),
            ("rx/hwmon/hwmon6/freq2_input", "96000000"),
            ("rx/pp_dpm_sclk", "0: 400Mhz *"),
            ("rx/smartshift_apu_power", "0%"),
        ]);
        assert_eq!(out.get("rx.edge").unwrap().value, Ok(Number(43.0)));
        assert_eq!(out.get("rx.junction").unwrap().value, Ok(Number(61.6)));
        assert_eq!(
            out.get("rx.edge.crit_hyst").unwrap().value,
            Ok(Number(-273150.))
        );
        assert_eq!(out.get("rx.mclk").unwrap().value, Ok(Number(96.0)));
        assert_eq!(
            out.get("rx.pp_dpm_sclk").unwrap().value,
            Ok(Text("0: 400Mhz *".into()))
        );
        assert!(out.get("rx.sclk").unwrap().value.is_err());
        assert_eq!(out.get("rx.smartshift_apu").unwrap().value, Ok(Number(0.0)));
        assert!(out.get("rx.smartshift_dgpu").unwrap().value.is_err());
    }
}
