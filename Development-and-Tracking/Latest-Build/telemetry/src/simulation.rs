//! Offline demonstration. Synthetic files exercise the production parsers.
//! No fallback from the live collector to these values exists.
use super::{DGPU, IGPU};
use std::collections::BTreeMap;

pub(super) fn files(tick: u64) -> BTreeMap<String, String> {
    let wave = |period: u64| {
        let phase = tick % period;
        phase.min(period - phase)
    };
    let mut files = BTreeMap::new();
    let mut put = |p: &str, v: &str| {
        files.insert(p.to_string(), v.to_string());
    };
    let cpu = "/sys/devices/system/cpu";
    put("/sys/class/dmi/id/product_name", "ASUS FA617NT");
    put("/sys/class/dmi/id/board_name", "FA617NT");
    put("/sys/class/dmi/id/bios_version", "Demo firmware");
    put("/proc/sys/kernel/osrelease", "Demo Linux");
    put("/services/helper", "Offline");
    put("/services/ppd", "Offline");
    put(
        "/proc/cpuinfo",
        "processor : 0\nmodel name : AMD Ryzen 7 7735HS\nphysical id : 0\ncore id : 0\ncpu cores : 1",
    );
    put(&format!("{cpu}/online"), "0");
    // /proc/stat exposes cumulative counters. Even when a poll is skipped
    // the delta must describe the whole interval without a counter reset.
    let load = [
        30, 30, 30, 27, 19, 23, 18, 21, 44, 62, 45, 28, 26, 28, 20, 17, 12, 19, 15, 22, 32, 38, 21,
    ];
    let period = load.len() as u64;
    let busy = tick / period * load.iter().sum::<u64>()
        + load[..(tick % period) as usize].iter().sum::<u64>();
    let stat = format!("{busy} 0 0 {} 0 0 0 0", tick * 100 - busy);
    put("/proc/stat", &format!("cpu {stat}\ncpu0 {stat}"));
    for (file, value) in [
        ("scaling_cur_freq", "3300000"),
        ("scaling_governor", "powersave"),
        ("scaling_driver", "amd-pstate-epp"),
        ("energy_performance_preference", "balance_performance"),
        ("scaling_max_freq", "4750000"),
        ("cpuinfo_max_freq", "4750000"),
        ("scaling_min_freq", "400000"),
        ("cpuinfo_min_freq", "400000"),
        ("boost", "1"),
    ] {
        put(&format!("{cpu}/cpu0/cpufreq/{file}"), value);
    }
    put("/sys/class/hwmon/hwmon1/name", "k10temp");
    for (i, sensor, label, degrees) in [
        (5, "nvme", "Composite", 42),
        (6, "spd5118", "DIMM 1", 44),
        (7, "spd5118", "DIMM 2", 43),
        (8, "acpitz", "Thermal zone", 41),
    ] {
        let dir = format!("/sys/class/hwmon/hwmon{i}");
        put(&format!("{dir}/name"), sensor);
        put(&format!("{dir}/temp1_label"), label);
        put(&format!("{dir}/temp1_input"), &(degrees * 1000).to_string());
    }
    put("/sys/class/hwmon/hwmon1/temp1_label", "Tctl");
    put(
        "/sys/class/hwmon/hwmon1/temp1_input",
        &((43 + wave(24) + wave(7)) * 1000).to_string(),
    );
    put(
        "/sys/firmware/efi/efivars/AsusAmdAaSag-00000000-0000-0000-0000-000000000001",
        "\x07\0\0\0\x01",
    );
    put(
        "/sys/bus/platform/drivers/amd-pmf/AMDI0102:00/uevent",
        "DRIVER=amd-pmf",
    );
    put("/sys/kernel/ryzen_smu_drv/pm_table_version", "\x05\0E\0");
    put(
        "/sys/kernel/debug/amd_pmf/current_power_limits",
        "stt_min:145000",
    );
    let asus = "/sys/devices/platform/asus-nb-wmi";
    let fans = format!("{asus}/hwmon/hwmon2");
    for (file, value) in [
        ("gpu_mux_mode", "1"),
        ("panel_od", "0"),
        ("dgpu_disable", "0"),
        ("throttle_thermal_policy", "0"),
        ("leds/asus::kbd_backlight/brightness", "2"),
        ("leds/asus::kbd_backlight/max_brightness", "3"),
        ("leds/asus::kbd_backlight/kbd_rgb_mode", "0 1 0 0 0 2"),
    ] {
        put(&format!("{asus}/{file}"), value);
    }
    for (n, fan, rpm) in [
        (1, "cpu", 2600 + 100 * wave(20)),
        (2, "gpu", 3100 + 100 * wave(26)),
    ] {
        put(&format!("{fans}/fan{n}_label"), &format!("{fan}_fan"));
        put(&format!("{fans}/fan{n}_input"), &rpm.to_string());
        put(&format!("{fans}/pwm{n}_enable"), "2");
        for point in 1..=8 {
            put(
                &format!("{fans}/pwm{n}_auto_point{point}_temp"),
                &(20 + point * 8).to_string(),
            );
            put(
                &format!("{fans}/pwm{n}_auto_point{point}_pwm"),
                &(point * 30).to_string(),
            );
        }
    }

    for (pci, card, edge) in [(IGPU, 0, 39 + wave(14)), (DGPU, 1, 37 + wave(26) + wave(5))] {
        let root = format!("{pci}/hwmon/hwmon{}", card + 3);
        put(&format!("{pci}/power/runtime_status"), "active");
        put(
            &format!("{pci}/gpu_busy_percent"),
            &(5 + wave(36) * 2 + wave(9) * 3).to_string(),
        );
        put(&format!("{pci}/power_dpm_force_performance_level"), "auto");
        put(&format!("{pci}/mem_info_vram_used"), "268435456");
        for (file, value) in [
            ("name", "amdgpu"),
            ("freq1_label", "sclk"),
            ("freq1_input", "800000000"),
            ("power1_label", "PPT"),
            ("temp1_label", "edge"),
            ("power1_input", "21000000"),
            ("power1_cap", "110000000"),
            ("power1_cap_min", "90000000"),
            ("power1_cap_max", "120000000"),
            ("power1_cap_default", "100000000"),
        ] {
            put(&format!("{root}/{file}"), value);
        }
        put(&format!("{root}/temp1_input"), &(edge * 1000).to_string());
        let watts = if pci == DGPU {
            22 + wave(18)
        } else {
            14 + wave(13)
        };
        put(
            &format!("{root}/power1_average"),
            &(watts * 1_000_000).to_string(),
        );
    }
    put(
        "/ryzenadj.txt",
        &format!(
            "CPU Family: Rembrandt\nPM Table Version: 450005\n| THM VALUE CORE | {} |\n| STAPM LIMIT | 174 |\n| STT VALUE APU | 36.7 |\n| STT VALUE dGPU | 40.8 |\n| PPT VALUE APU | 10.618 |\n| PPT VALUE FAST | {}.4 |",
            45 + wave(24),
            12 + wave(39)
        ),
    );
    files
}
