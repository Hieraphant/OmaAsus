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
    let info=(0..16).map(|i|format!("processor : {i}\nmodel name : AMD Ryzen 7 7735HS\nphysical id : 0\ncore id : {}\ncpu cores : 8\n",i%8)).collect::<Vec<_>>().join("\n");
    put("/proc/cpuinfo", &info);
    put(&format!("{cpu}/online"), "0-15");
    put(&format!("{cpu}/smt/control"), "on");
    put(&format!("{cpu}/amd_pstate/status"), "active");
    for (file, value) in [
        ("type", "Battery"),
        ("capacity", "86"),
        ("status", "Discharging"),
        ("charge_control_end_threshold", "90"),
    ] {
        put(&format!("/sys/class/power_supply/BAT0/{file}"), value);
    }
    // /proc/stat exposes cumulative counters. Even when a poll is skipped
    // the delta must describe the whole interval without a counter reset.
    let load = [
        30, 30, 30, 27, 19, 23, 18, 21, 44, 62, 45, 28, 26, 28, 20, 17, 12, 19, 15, 22, 32, 38, 21,
    ];
    let period = load.len() as u64;
    let busy = tick / period * load.iter().sum::<u64>()
        + load[..(tick % period) as usize].iter().sum::<u64>();
    let stat = format!("{busy} 0 0 {} 0 0 0 0", tick * 100 - busy);
    let mut stats = format!("cpu {stat}");
    for i in 0..16 {
        stats.push_str(&format!("\ncpu{i} {stat}"));
        put(
            &format!("{cpu}/cpu{i}/cpufreq/amd_pstate_prefcore_ranking"),
            if i % 8 == 6 { "180" } else { "150" },
        );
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
            put(&format!("{cpu}/cpu{i}/cpufreq/{file}"), value);
        }
    }
    put("/proc/stat", &stats);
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
        // Simulated PCI state tables deliberately differ from hwmon frequencies.
        let rx = pci == DGPU;
        for (file, value) in [
            ("current_link_speed", "16.0 GT/s PCIe"),
            ("max_link_speed", "16.0 GT/s PCIe"),
            ("current_link_width", if rx { "8" } else { "16" }),
            ("max_link_width", if rx { "8" } else { "16" }),
            ("d3cold_allowed", "1"),
            ("vcn_busy_percent", "0"),
            ("mem_info_gtt_used", "14135296"),
            ("mem_info_gtt_total", "33308270592"),
            ("mem_info_vis_vram_used", "16650240"),
            (
                "mem_info_vis_vram_total",
                if rx { "8573157376" } else { "536870912" },
            ),
            (
                "mem_info_vram_total",
                if rx { "8573157376" } else { "536870912" },
            ),
            (
                "pp_dpm_sclk",
                if rx {
                    "0: 255Mhz\n1: 919Mhz *\n2: 2208Mhz"
                } else {
                    "0: 200Mhz\n1: 400Mhz *\n2: 2200Mhz"
                },
            ),
            (
                "pp_dpm_fclk",
                if rx {
                    "0: 500Mhz\n1: 2024Mhz *\n2: 2161Mhz"
                } else {
                    "0: 400Mhz\n1: 1800Mhz *"
                },
            ),
            (
                "pp_dpm_mclk",
                if rx {
                    "0: 96Mhz\n1: 456Mhz\n2: 772Mhz\n3: 1124Mhz *"
                } else {
                    "0: 1000Mhz *\n1: 2400Mhz"
                },
            ),
            (
                "pp_dpm_socclk",
                if rx {
                    "0: 417Mhz\n1: 1129Mhz *\n2: 1280Mhz"
                } else {
                    "0: 400Mhz *\n1: 600Mhz\n2: 720Mhz\n3: 800Mhz\n4: 900Mhz\n5: 1028Mhz\n6: 1200Mhz\n7: 1200Mhz"
                },
            ),
            (
                "pp_dpm_dclk",
                if rx {
                    "S: 25Mhz *\n1: 513Mhz\n2: 2200Mhz"
                } else {
                    "0: 400Mhz *\n1: 533Mhz\n2: 600Mhz\n3: 654Mhz\n4: 720Mhz\n5: 800Mhz\n6: 900Mhz\n7: 1028Mhz"
                },
            ),
            (
                "pp_dpm_vclk",
                if rx {
                    "S: 25Mhz *\n1: 513Mhz\n2: 2934Mhz"
                } else {
                    "0: 400Mhz *\n1: 600Mhz\n2: 720Mhz\n3: 800Mhz\n4: 900Mhz\n5: 1028Mhz\n6: 1200Mhz\n7: 1440Mhz"
                },
            ),
        ] {
            put(&format!("{pci}/{file}"), value);
        }
        put(&format!("{root}/in0_label"), "vddgfx");
        put(
            &format!("{root}/in0_input"),
            if rx { "870" } else { "1190" },
        );
        if rx {
            for (file, value) in [
                ("mem_busy_percent", "1"),
                ("mem_info_vram_vendor", "Samsung"),
                ("smartshift_apu_power", "0%"),
                ("smartshift_dgpu_power", "2%"),
            ] {
                put(&format!("{pci}/{file}"), value);
            }
            for (file, value) in [
                ("freq2_label", "mclk"),
                ("freq2_input", "1124000000"),
                ("temp2_label", "junction"),
                ("temp3_label", "mem"),
            ] {
                put(&format!("{root}/{file}"), value);
            }
            for (n, offset, crit) in [(1, 0, 100), (2, 9, 110), (3, 5, 108)] {
                let stem = format!("{root}/temp{n}");
                put(
                    &format!("{stem}_input"),
                    &((edge + offset) * 1000).to_string(),
                );
                put(&format!("{stem}_crit"), &(crit * 1000).to_string());
                put(&format!("{stem}_crit_hyst"), "-273150");
                put(
                    &format!("{stem}_emergency"),
                    &((crit + 5) * 1000).to_string(),
                );
            }
        } else {
            put(&format!("{root}/in1_label"), "vddnb");
            put(&format!("{root}/in1_input"), "1020");
            put(
                &format!("{pci}/pp_od_clk_voltage"),
                "OD_SCLK:\n0: 200Mhz\n1: 2200Mhz\nOD_RANGE:\nSCLK: 200Mhz 2200Mhz",
            );
        }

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
            "CPU Family: Rembrandt\nPM Table Dump of Version: 450005\n| 0x0A84 | 0x40A00000 | 5 |\n| 0x0A80 | 0x3F800000 | 1 |\nPM Table Version: 450005\n| STAPM VALUE | 18.253 |\n| PPT LIMIT FAST | 174 |\n| PPT LIMIT SLOW | 145 |\n| PPT VALUE SLOW | 17.195 |\n| PPT LIMIT APU | 80 |\n| THM LIMIT CORE | 95.001 |\n| STT LIMIT APU | 53 |\n| STT LIMIT dGPU | 53 |\n| TDC LIMIT VDD | 65 |\n| TDC VALUE VDD | 3.426 |\n| TDC LIMIT SOC | 15 |\n| TDC VALUE SOC | 2.219 |\n| EDC LIMIT VDD | 140 |\n| EDC VALUE VDD | 103.789 |\n| EDC LIMIT SOC | 20 |\n| EDC VALUE SOC | 0.049 |\n| THM VALUE CORE | {} |\n| STAPM LIMIT | 174 |\n| STT VALUE APU | 36.7 |\n| STT VALUE dGPU | 40.8 |\n| PPT VALUE APU | 10.618 |\n| PPT VALUE FAST | {}.4 |",
            45 + wave(24),
            12 + wave(39)
        ),
    );
    files
}
