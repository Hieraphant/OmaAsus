//! Page projections contain only IDs. All windows resolve them against the same
//! store. Quick reuses these routes including the full device detail sections.
use super::{CPU_FAN, GPU_FAN, Page, Store};
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct Section<'a> {
    pub name: &'static str,
    pub keys: Vec<&'a str>,
}

fn route(page: Page, quick: bool, key: &str) -> Option<(u8, &'static str)> {
    use Page::*;
    if key.starts_with("error.") {
        return Some((0, "Acquisition error"));
    }
    let rpm = matches!(key, CPU_FAN | GPU_FAN);
    let gpu = key.starts_with("rx.") || key.starts_with("igpu.");
    Some(match page {
        Dashboard => match key {
            "cpu.tctl" | "igpu.edge" | "rx.edge" => (1, "Temperature history"),
            "cpu.load" | "cpu.fastest" | "rx.busy" | "rx.sclk" => (2, "Load & clocks"),
            "apu.core.value"
            | "cpu.package"
            | "apu.skin_apu.value"
            | "apu.apu.value"
            | "apu.skin_dgpu.value"
            | "rx.power" => (3, "Core, skin & power"),
            _ if rpm => (4, "Fan speeds"),
            "apu.fast.value" | "apu.stapm.limit" => (5, "RyzenAdj · package"),
            _ if key.starts_with("aux.") => (6, "Other temperatures"),
            "rx.status" | "igpu.status" | "system.helper" => (7, "Device status"),
            "rx.cap"
            | "rx.cap_min"
            | "rx.cap_max"
            | "keyboard.brightness"
            | "keyboard.max_brightness"
                if quick =>
            {
                (8, "Quick readings")
            }
            _ => return None,
        },
        Processor => match key {
            "cpu.model" | "cpu.online" | "cpu.cores" | "cpu.threads" | "cpu.pstate" | "cpu.smt"
            | "cpu.boost" | "cpu.tctl" | "cpu.load" | "cpu.fastest" | "cpu.package" => {
                (1, "Processor")
            }
            "apu.stapm_time" | "apu.slow_time" | "apu.stt_min" => (3, "Supplemental limits"),
            "apu.family" | "apu.version" | "apu.table_version" | "apu.smu_version" => {
                (4, "RyzenAdj report")
            }
            _ if key.starts_with("apu.") => (2, "RyzenAdj · limits & measurements"),
            _ if key.starts_with("cpu.core.")
                && (key.ends_with(".mhz")
                    || key.ends_with(".load")
                    || key.ends_with(".preferred")) =>
            {
                (5, "Logical CPUs")
            }
            _ if key.starts_with("cpu.core.") => (6, "CPU frequency policies"),
            _ => return None,
        },
        Graphics if gpu => {
            let rx = key.starts_with("rx.");
            if key.contains(".pp_") {
                if rx {
                    (5, "RX 7700S · clock tables")
                } else {
                    (4, "680M · clock tables")
                }
            } else if rx {
                (2, "RX 7700S")
            } else {
                (1, "Radeon 680M")
            }
        }
        Cooling if rpm || key == "fan.table" => (1, "ASUS cooling"),
        Cooling if key.starts_with("fan.cpu.") => (2, "CPU fan · active table"),
        Cooling if key.starts_with("fan.gpu.") => (3, "GPU fan · active table"),
        Asus if key.starts_with("asus.") => (1, "ASUS platform"),
        Asus if key.starts_with("keyboard.") => (2, "Keyboard lighting"),
        Settings if key.starts_with("system.files.") || key == "system.helper" => {
            (4, "Hardware helper")
        }
        Settings if key.starts_with("system.battery") || key.starts_with("system.power.") => {
            (2, "Battery & power supply")
        }
        Settings
            if key.starts_with("system.")
                || matches!(
                    key,
                    "cpu.model"
                        | "cpu.cores"
                        | "cpu.threads"
                        | "igpu.identity"
                        | "rx.identity"
                        | "rx.status"
                        | "igpu.status"
                ) =>
        {
            (1, "System inventory")
        }
        Settings
            if rpm
                || key.starts_with("keyboard.")
                || matches!(
                    key,
                    "igpu.mode" | "rx.mode" | "fan.cpu.mode" | "fan.gpu.mode"
                ) =>
        {
            (3, "Device sources")
        }
        _ => return None,
    })
}

impl Store {
    pub fn sections(&self, page: Page, quick: bool) -> Vec<Section<'_>> {
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        for key in self.keys() {
            if let Some(group) = route(page, quick, key) {
                groups.entry(group).or_default().push(key);
            }
        }
        let priority = [
            "asus.gpu_mode",
            "asus.sag",
            "asus.panel_od",
            "keyboard.brightness",
            "keyboard.max_brightness",
            "keyboard.effect",
            "keyboard.speed",
            "keyboard.persistence",
            "cpu.tctl",
            "igpu.edge",
            "rx.edge",
            "cpu.load",
            "cpu.fastest",
            "rx.busy",
            "rx.sclk",
            "apu.core.value",
            "cpu.package",
            "apu.skin_apu.value",
            "apu.apu.value",
            "apu.skin_dgpu.value",
            "rx.power",
            "rx.cap",
            "rx.cap_min",
            "rx.cap_max",
            "rx.cap_default",
            "rx.cap_range",
        ];
        groups
            .into_iter()
            .map(|((_, name), mut keys)| {
                keys.sort_by_key(|k| priority.iter().position(|x| x == k).unwrap_or(usize::MAX));
                Section { name, keys }
            })
            .collect()
    }
}
