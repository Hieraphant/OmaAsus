//! A single RyzenAdj report feeds the full editor and all summary views.
//! PMF is an independent, read-only kernel source. Never access the SMN mailbox.
use super::{Batch, Scan};
use std::collections::BTreeMap;

const INFO: &str = "RyzenAdj --info";
const LIMITS: &str = "/sys/kernel/debug/amd_pmf/current_power_limits";
const DRIVER: &str = "/sys/bus/platform/drivers/amd-pmf";
const TABLE: &str = "/sys/kernel/ryzen_smu_drv/pm_table_version";

// The label on each side of LIMIT or VALUE, exactly as printed by RyzenAdj.
const PAIRS: [(&str, &str, &str, &str); 11] = [
    ("stapm", "STAPM", "", "W"),
    ("fast", "PPT", " FAST", "W"),
    ("slow", "PPT", " SLOW", "W"),
    ("apu", "PPT", " APU", "W"),
    ("core", "THM", " CORE", "°C"),
    ("skin_apu", "STT", " APU", "°C"),
    ("skin_dgpu", "STT", " dGPU", "°C"),
    ("tdc_vdd", "TDC", " VDD", "A"),
    ("tdc_soc", "TDC", " SOC", "A"),
    ("edc_vdd", "EDC", " VDD", "A"),
    ("edc_soc", "EDC", " SOC", "A"),
];

fn seconds(raw: &str) -> Option<f64> {
    let hex = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X"))?;
    if hex.len() != 8 {
        return None;
    }
    let value = f64::from(f32::from_bits(u32::from_str_radix(hex, 16).ok()?));
    (0.0..=f64::from(u32::MAX))
        .contains(&value)
        .then_some(value)
}

fn skin_limit(scan: &Scan) -> Result<f64, String> {
    let bound = scan.list(DRIVER)?.iter().any(|entry| {
        // Exclude the driver's bind/unbind controls and module link.
        entry.contains(':') || entry.starts_with("amd-pmf.")
    });
    if !bound {
        return Err("No bound amd-pmf kernel reader".into());
    }
    let supported = ["board_name", "product_name"].iter().any(|name| {
        scan.read(&format!("/sys/class/dmi/id/{name}"))
            .is_ok_and(|s| {
                s.split(|c: char| !c.is_ascii_alphanumeric())
                    .any(|part| part.eq_ignore_ascii_case("FA617NT"))
            })
    });
    // ryzen_smu exposes the four-byte little-endian version, not ASCII digits.
    if !supported || scan.bytes(TABLE)? != 0x450005_u32.to_le_bytes() {
        return Err("Unverified FA617NT PM table for STT_MIN_LIMIT".into());
    }
    let limits = scan.read(LIMITS)?;
    let mut words = limits.split_ascii_whitespace();
    while let Some(word) = words.next() {
        if let Some(value) = word.strip_prefix("stt_min:") {
            let raw = if value.is_empty() {
                words.next().unwrap_or_default()
            } else {
                value
            };
            return raw
                .parse::<u32>()
                .ok()
                .filter(|&mw| mw != u32::MAX)
                .map(|mw| f64::from(mw) / 1000.0)
                .ok_or_else(|| "Invalid kernel stt_min in mW".into());
        }
    }
    Err("Kernel PMF did not report stt_min".into())
}

/// Read the bound FA617NT kernel PMF provider once, without any mailbox access.
pub fn read_stt_min() -> Result<f64, String> {
    skin_limit(&Scan::default())
}

pub(super) fn collect(scan: &Scan, out: &mut Batch, output: Result<&str, String>) {
    parse(out, output);
    out.number(
        "apu.stt_min",
        "STT_MIN_LIMIT",
        LIMITS,
        "W",
        skin_limit(scan),
    );
}

/// Decode a supplied report using the same labels, native units and validated
/// table offsets as the scheduled reader. Never substitute a VALUE for LIMIT.
pub fn parse_ryzen_limits(report: &str) -> BTreeMap<String, f64> {
    let mut out = Batch::default();
    parse(&mut out, Ok(report));
    out.0
        .into_iter()
        .filter(|(k, _)| {
            k.ends_with(".limit") || matches!(k.as_str(), "apu.stapm_time" | "apu.slow_time")
        })
        .filter_map(|(k, field)| Some((k, field.numeric().filter(|v| *v >= 0.0)?)))
        .collect()
}

// Never accept a conflicting duplicate as an authoritative readback.
fn record(map: &mut BTreeMap<String, Option<f64>>, name: &str, n: Option<f64>) {
    map.entry(name.to_ascii_uppercase())
        .and_modify(|v| {
            if *v != n {
                *v = None
            }
        })
        .or_insert(n);
}

fn parse(out: &mut Batch, output: Result<&str, String>) {
    let mut headers = BTreeMap::new();
    let mut values = BTreeMap::new();
    let mut offsets = BTreeMap::new();
    let mut supported_dump = false;
    for line in output.as_deref().unwrap_or_default().lines().map(str::trim) {
        if let Some(row) = line.strip_prefix('|') {
            let mut cells = row.split('|').map(str::trim);
            let (Some(name), Some(raw)) = (cells.next(), cells.next()) else {
                continue;
            };
            if name.starts_with("0x") || name.starts_with("0X") {
                if supported_dump
                    && (name.eq_ignore_ascii_case("0x0A80") || name.eq_ignore_ascii_case("0x0A84"))
                {
                    record(&mut offsets, name, seconds(raw));
                }
            } else {
                record(
                    &mut values,
                    name,
                    raw.parse::<f64>().ok().filter(|v| v.is_finite()),
                );
            }
        } else if let Some((name, value)) = line.split_once(':') {
            let name = match name.trim() {
                "RyzenAdj Version" => "Version",
                name => name,
            };
            let value = value.trim();
            supported_dump = name == "PM Table Dump of Version" && value == "450005";
            if !value.is_empty() {
                headers.insert(name, value);
            }
        }
    }
    let missing = |name: &str| {
        output
            .as_ref()
            .err()
            .cloned()
            .unwrap_or_else(|| format!("No valid {name} in RyzenAdj report"))
    };
    for (key, label) in [
        ("apu.family", "CPU Family"),
        ("apu.version", "Version"),
        ("apu.table_version", "PM Table Version"),
        ("apu.smu_version", "SMU BIOS Interface Version"),
    ] {
        out.text(
            key,
            label,
            INFO,
            headers
                .get(label)
                .map(|s| s.to_string())
                .ok_or_else(|| missing(label)),
        );
    }
    for (key, prefix, suffix, unit) in PAIRS {
        for (part, column) in [("limit", "LIMIT"), ("value", "VALUE")] {
            let name = format!("{prefix} {column}{suffix}");
            let value = values
                .get(&name.to_ascii_uppercase())
                .copied()
                .flatten()
                .ok_or_else(|| missing(&name));
            out.number(&format!("apu.{key}.{part}"), &name, INFO, unit, value);
        }
    }
    let rembrandt = headers.get("CPU Family") == Some(&"Rembrandt")
        && headers.get("PM Table Version") == Some(&"450005");
    for (key, label, offset) in [
        ("apu.stapm_time", "StapmTimeConst", "0x0A80"),
        ("apu.slow_time", "SlowPPTTimeConst", "0x0A84"),
    ] {
        let reported = values
            .get(&label.to_ascii_uppercase())
            .copied()
            .flatten()
            .filter(|s| (0.0..=f64::from(u32::MAX)).contains(s));
        if let Some(s) = reported {
            out.number(key, label, INFO, "s", Ok(s));
        } else {
            let value = offsets
                .get(&offset.to_ascii_uppercase())
                .copied()
                .flatten()
                .filter(|_| rembrandt)
                .ok_or_else(|| missing(label));
            out.number(
                key,
                label,
                &format!("RyzenAdj Rembrandt 450005 {offset}"),
                "s",
                value,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Value;
    use super::*;

    fn read(report: &str) -> Batch {
        let mut out = Batch::default();
        collect(&Scan::fixture(&[]), &mut out, Ok(report));
        out
    }

    #[test]
    fn maps_all_eleven_pairs_independently() {
        let names = [
            "STAPM", "PPT FAST", "PPT SLOW", "PPT APU", "THM CORE", "STT APU", "STT dGPU",
            "TDC VDD", "TDC SoC", "EDC VDD", "EDC SoC",
        ];
        let mut report = String::new();
        for (i, name) in names.into_iter().enumerate() {
            let (head, tail) = name.split_once(' ').unwrap_or((name, ""));
            report.push_str(&format!(
                "| {head} LIMIT {tail} | {} |\n| {head} VALUE {tail} | {i} |\n",
                i + 100
            ));
        }
        let out = read(&report);
        for (i, (key, ..)) in PAIRS.iter().enumerate() {
            for (part, expected) in [("limit", i + 100), ("value", i)] {
                assert_eq!(
                    out.get(&format!("apu.{key}.{part}")).unwrap().value,
                    Ok(Value::Number(expected as f64))
                );
            }
        }
        let out = read("| PPT VALUE FAST | 0 |\n| STT VALUE APU | NaN |\n| THM LIMIT CORE | inf |");
        assert_eq!(
            out.get("apu.fast.value").unwrap().value,
            Ok(Value::Number(0.))
        );
        for id in [
            "apu.fast.limit",
            "apu.skin_apu.value",
            "apu.core.limit",
            "apu.stt_min",
        ] {
            assert!(out.get(id).unwrap().value.is_err());
        }
    }

    #[test]
    fn verifies_metadata_and_decodes_only_named_f32_offsets() {
        let report = "CPU Family: Rembrandt\nPM Table Dump of Version: 450005\n\
            | 0x0A84 | 0x40A00000 | 5 |\n| 0x0A80 | 0x3F800000 | 1 |\n\
            PM Table Version: 450005\n| SlowPPTTimeConst | nan |";
        let out = read(report);
        assert_eq!(
            out.get("apu.stapm_time").unwrap().value,
            Ok(Value::Number(1.))
        );
        assert_eq!(
            out.get("apu.slow_time").unwrap().value,
            Ok(Value::Number(5.))
        );
        for input in [
            report.replace("Rembrandt", "Phoenix"),
            report.replace("Table Version: 450005", "Table Version: 450004"),
            report.replace("Dump of Version: 450005", "Dump of Version: 450004"),
            report.replace("40A00000", "7FC00000"),
            report.replace("40A00000", "40A0"),
        ] {
            assert!(read(&input).get("apu.slow_time").unwrap().value.is_err());
        }
    }

    #[test]
    fn pm_table_version_is_exact_binary_data() {
        for version in ["\x05\0E\0\n", "\x05\0E", "450005", "\x04\0E\0"] {
            let scan = Scan::fixture(&[
                (&format!("{DRIVER}/AMDI0102:00/uevent"), "DRIVER=amd-pmf"),
                ("/sys/class/dmi/id/board_name", "FA617NT"),
                (TABLE, version),
                (LIMITS, "stt_min:145000"),
            ]);
            assert!(skin_limit(&scan).is_err());
            assert_eq!(scan.calls(LIMITS), 0);
        }
    }

    #[test]
    fn independent_pmf_reader_requires_the_bound_device_and_exact_field() {
        for (device, limits, expected) in [
            (
                "AMDI0102:00",
                "spl:174000 stt_min:145125 stt[APU]:53",
                Some(145.125),
            ),
            ("AMDI0102:00", "stt_min: 0", Some(0.0)),
            ("AMDI0102:00", "stt[APU]:53", None),
            ("AMDI0102:00", "stt_min:4294967295", None),
            ("module", "stt_min:145000", None),
        ] {
            let device_path = format!("{DRIVER}/{device}/uevent");
            let scan = Scan::fixture(&[
                (&device_path, "DRIVER=amd-pmf"),
                ("/sys/class/dmi/id/board_name", "FA617NT"),
                (TABLE, "\x05\0E\0"),
                (LIMITS, limits),
            ]);
            let mut out = Batch::default();
            collect(&scan, &mut out, Err("RyzenAdj unavailable".into()));
            assert_eq!(
                out.get("apu.stt_min").unwrap().value.as_ref().ok(),
                expected.map(Value::Number).as_ref()
            );
            assert!(out.get("apu.fast.value").unwrap().value.is_err());
        }
    }
}
