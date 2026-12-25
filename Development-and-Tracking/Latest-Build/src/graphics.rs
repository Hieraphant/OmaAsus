//! Both surfaces resolve the same PCI-specific drafts and immutable sample.
//! Clock tables describe driver states. Only hwmon supplies measured clocks.
use crate::panel::*;
use iced::{
    Center, Color, Fill, color,
    widget::{Row, column, container, row, space, text, text_input},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Adapter {
    Radeon,
    Rx,
}
use Adapter::{Radeon, Rx};

const MODES: [(&str, &str); 8] = [
    ("Unmanaged", ""),
    ("Auto", "auto"),
    ("Low", "low"),
    ("High", "high"),
    ("Standard", "profile_standard"),
    ("Min core clock", "profile_min_sclk"),
    ("Min memory clock", "profile_min_mclk"),
    ("Peak", "profile_peak"),
];

fn mode_label(raw: &str) -> &str {
    MODES
        .iter()
        .find(|(_, key)| *key == raw)
        .map_or(raw, |(name, _)| name)
}

impl Adapter {
    fn key(self, name: &str) -> String {
        let id = if self == Rx { "rx" } else { "igpu" };
        format!("{id}.{name}")
    }
    fn title(self) -> &'static str {
        if self == Rx {
            "RX 7700S"
        } else {
            "Radeon 680M"
        }
    }
    fn pci(self) -> &'static str {
        if self == Rx {
            "0000:03:00.0"
        } else {
            "0000:78:00.0"
        }
    }
    fn group(self) -> &'static str {
        if self == Rx {
            "RX 7700S (0000:03:00.0) · "
        } else {
            "Radeon 680M (0000:78:00.0) · "
        }
    }
    fn mode(self) -> String {
        format!("{}Performance mode", self.group())
    }
    fn cap(self) -> String {
        format!("{}Power cap (W)", self.group())
    }
    fn accent(self) -> Color {
        if self == Rx {
            color!(0x44e4d7)
        } else {
            color!(0xc8a7ff)
        }
    }
    fn active(self, v: &View<'_>) -> bool {
        v.string(&self.key("status")) == Some("active")
    }
}

// Bounds arrive from independent µW readings, already converted to W. Never
// round them for validation or retain either endpoint across snapshots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Limits(u64, u64);

type Bounds = Result<Limits, &'static str>;

fn rx_limits(label: Option<&str>, min: Option<f64>, max: Option<f64>) -> Bounds {
    if label != Some("PPT") {
        return Err("Unverified PPT channel. Raw cap readings are in Sources.");
    }
    limits(min, max)
}

fn limits(min: Option<f64>, max: Option<f64>) -> Bounds {
    let (Some(lo), Some(hi)) = (min, max) else {
        return Err("Both live limits are required.");
    };
    if !lo.is_finite()
        || !hi.is_finite()
        || lo < 0.
        || lo > hi
        || hi > (u64::MAX / 1_000_000) as f64
    {
        return Err("Invalid power limits.");
    }
    if lo.ceil() > hi.floor() {
        return Err("No whole watt fits this range.");
    }
    Ok(Limits(lo.ceil() as u64, hi.floor() as u64))
}

impl Limits {
    fn hint(self) -> String {
        if self.0 == self.1 {
            format!("Only {} W is available.", self.0)
        } else {
            format!("Enter {}–{} W in whole watts.", self.0, self.1)
        }
    }
    fn accepts(self, raw: &str) -> bool {
        raw.bytes().all(|b| b.is_ascii_digit())
            && raw
                .parse::<u64>()
                .is_ok_and(|n| (self.0..=self.1).contains(&n))
    }
}

fn watts(v: &View<'_>, key: &str) -> String {
    // Show sub-watt boundaries without rounding to a misleading whole watt.
    v.number(key).map_or_else(
        || v.value(key),
        |n| {
            let s = format!("{n:.6}");
            format!("{} W", s.trim_end_matches('0').trim_end_matches('.'))
        },
    )
}

fn metric(label: &str, value: String, ink: Color) -> Tile {
    let absent = matches!(value.as_str(), "Stale" | "Unavailable");
    column![
        note(label),
        text(value)
            .size(if absent { 12 } else { 15 })
            .color(if absent { MUTED } else { ink })
    ]
    .spacing(3)
    .width(Fill)
    .into()
}

fn activity(v: &View<'_>, gpu: Adapter) -> Tile {
    let values = row![
        metric("Busy", v.value(&gpu.key("busy")), gpu.accent()),
        metric("Edge", v.value(&gpu.key("edge")), gpu.accent()),
        metric("VRAM used", v.value(&gpu.key("vram_used")), WHITE),
    ]
    .spacing(5);
    let mut body = column![values].spacing(4);
    for (key, name) in [("busy", "Load"), ("edge", "Edge"), ("vram_used", "VRAM")] {
        if let Some(reason) = v.problem(&gpu.key(key)) {
            body = body.push(note(format!("{name} · {reason}")));
        }
    }
    body.into()
}

fn power(v: &View<'_>, bounds: Bounds) -> Tile {
    let key = Rx.cap();
    let draft = v.draft(&key);
    let mut input = text_input("Unmanaged", draft)
        .style(crate::ui::field)
        .size(13)
        .padding(6)
        .width(108);
    if bounds.is_ok() {
        input = input.on_input(|s| Message::Edit(Rx.cap(), s.trim().to_owned()));
    }
    let hint = match bounds {
        Ok(b) if !draft.is_empty() && !b.accepts(draft) => text(b.hint()).size(12).color(AMBER),
        Ok(b) => text(b.hint()).size(12).color(MUTED),
        Err(e) => text(e).size(12).color(AMBER),
    };
    let verified = v.string("rx.power_label") == Some("PPT");
    let reading = |key| {
        if verified {
            watts(v, key)
        } else if v.reading(key).is_some_and(|r| r.stale) {
            "Stale".to_owned()
        } else {
            "Unavailable".to_owned()
        }
    };
    let pair = |label, key, ink| metric(label, reading(key), ink);
    let mut body = column![
        tag("RX power"),
        row![
            pair("Average draw", "rx.power", AMBER),
            pair("Current cap", "rx.cap", AMBER)
        ]
        .spacing(6),
        row![
            pair("Minimum", "rx.cap_min", WHITE),
            pair("Maximum", "rx.cap_max", WHITE)
        ]
        .spacing(6),
        row![note("Cap draft"), space::horizontal(), input, note("W")]
            .spacing(5)
            .align_y(Center),
        hint
    ]
    .spacing(9);
    if let Some(reason) = v.session.issue_for(&key) {
        body = body.push(caption(reason).color(AMBER));
    }
    if verified {
        for (key, name) in [
            ("rx.power", "Draw"),
            ("rx.cap", "Cap"),
            ("rx.cap_min", "Minimum"),
            ("rx.cap_max", "Maximum"),
        ] {
            if let Some(reason) = v.problem(key) {
                body = body.push(note(format!("{name} · {reason}")));
            }
        }
    } else if let Some(reason) = v.problem("rx.power_label") {
        body = body.push(note(reason));
    }
    if !draft.is_empty() {
        body = body.push(btn(
            "Clear cap draft",
            false,
            Some(Message::Edit(key, String::new())),
        ));
    }
    if !v.quick || v.expanded("GPU details") {
        body = body.push(split("Default cap", reading("rx.cap_default")));
    }
    if !v.quick || v.expanded("GPU details") || !verified {
        body = body.push(split("Sensor", v.value("rx.power_label")));
    }
    container(body)
        .width(Fill)
        .padding(10)
        .style(|_| box_style(BACKGROUND, LINE))
        .into()
}

fn performance(v: &View<'_>, gpu: Adapter) -> Tile {
    let current = v.value(&gpu.key("mode"));
    let requested = gpu.mode();
    let mut choices = Row::new().spacing(4);
    for (name, raw) in MODES {
        choices = choices.push(btn(
            name,
            v.draft(&requested) == raw,
            Some(Message::Edit(requested.clone(), raw.into())),
        ));
    }
    let mut group = column![
        row![
            tag("Mode override"),
            space::horizontal(),
            caption(format!("Current · {}", mode_label(&current))).color(WHITE)
        ]
        .spacing(8)
        .align_y(Center),
        choices.wrap(),
    ]
    .spacing(6);
    if let Some(reason) = v.session.issue_for(&requested) {
        group = group.push(caption(reason).color(AMBER));
    }
    if let Some(reason) = v.problem(&gpu.key("mode")) {
        group = group.push(note(reason));
    }
    if gpu == Radeon {
        group = group.push(note(
            "An override also affects shared fabric and SoC clocks.",
        ));
    }
    group.into()
}

fn thermal_limits(v: &View<'_>) -> Tile {
    let key = "RX thresholds";
    let open = v.expanded(key);
    let mut table = column![btn(
        if open {
            "Hide thresholds"
        } else {
            "Thermal thresholds"
        },
        open,
        Some(Message::Fold(v.surface, key))
    )]
    .spacing(5);
    if open {
        for (key, name) in [("edge", "Edge"), ("junction", "Hotspot"), ("mem", "VRAM")] {
            table = table.push(tag(name));
            for (field, label) in [
                ("crit", "Critical"),
                ("emergency", "Emergency"),
                ("crit_hyst", "Hysteresis"),
            ] {
                table = table.push(split(label, v.value(&format!("rx.{key}.{field}"))));
            }
        }
    }
    table.into()
}

fn facts(v: &View<'_>, gpu: Adapter) -> Tile {
    let value = |k: &str| v.value(&gpu.key(k));
    let link = |prefix| {
        format!(
            "{} × {}",
            value(&format!("{prefix}_link_speed")),
            value(&format!("{prefix}_link_width"))
        )
    };
    let memory = |pool| {
        format!(
            "{} / {}",
            value(&format!("{pool}_used")),
            value(&format!("{pool}_total"))
        )
    };
    let mut facts = column![].spacing(6);
    if !v.quick {
        facts = facts.push(activity(v, gpu));
    }
    if gpu == Rx {
        facts = facts
            .push(
                row![
                    metric("Hotspot", value("junction"), WHITE),
                    metric("VRAM temp", value("mem"), WHITE)
                ]
                .spacing(5),
            )
            .push(thermal_limits(v));
    }
    let permission = value("d3cold_allowed");
    facts = facts
        .push(split("PCIe link", link("current")))
        .push(split("Maximum", link("max")))
        .push(split(
            "D3cold allowed",
            match permission.as_str() {
                "1" => "Yes",
                "0" => "No",
                other => other,
            },
        ))
        .push(split("VCN busy", value("vcn_busy")))
        .push(split("GTT", memory("gtt")))
        .push(split("Visible VRAM", memory("vis_vram")))
        .push(split("VRAM total", value("vram_total")));
    if gpu == Rx {
        facts = facts
            .push(split("Memory busy", value("mem_busy")))
            .push(split("VRAM vendor", value("vram_vendor")))
            .push(split("SmartShift to APU", value("smartshift_apu")))
            .push(split("SmartShift to RX", value("smartshift_dgpu")));
    }
    facts.into()
}

fn age(label: &str, elapsed: Option<std::time::Duration>) -> String {
    match elapsed {
        Some(time) => format!("{label} · {:.1} s ago", time.as_secs_f32()),
        None => format!("{label} · Pending"),
    }
}

fn clocks(v: &View<'_>, gpu: Adapter, width: f32) -> Tile {
    let channels: &[(&str, &str)] = match gpu {
        Rx => &[
            ("sclk", "Core clock"),
            ("mclk", "VRAM clock"),
            ("vddgfx", "Core voltage"),
        ],
        Radeon => &[
            ("sclk", "Core clock"),
            ("power", "APU package"),
            ("vddgfx", "CPU / iGPU rail"),
            ("vddnb", "SoC rail"),
        ],
    };
    let sensors = Row::new().spacing(6).extend(
        channels
            .iter()
            .map(|&(key, name)| metric(name, v.value(&gpu.key(key)), WHITE)),
    );
    // Clock sensors use the fast runtime sample. All DPM tables, memory
    // details and the mode are acquired in the separate Graphics frame.
    let tables_age = age("Details", v.reading(&gpu.key("pp_dpm_sclk")).map(|r| r.age));
    let mut body = column![sensors].spacing(8);
    for &(key, name) in channels {
        if let Some(reason) = v.problem(&gpu.key(key)) {
            body = body.push(note(format!("{name} · {reason}")));
        }
    }
    body = body.push(
        row![
            tag("DPM states"),
            space::horizontal(),
            caption(tables_age),
            caption("* Active")
        ]
        .spacing(8)
        .align_y(Center),
    );
    let tables = ["sclk", "mclk", "socclk", "fclk", "dclk", "vclk"];
    for chunk in tables.chunks(if width >= 510. { 6 } else { 3 }) {
        let mut grid = Row::new().spacing(4);
        for clk in chunk {
            let key = gpu.key(&format!("pp_dpm_{clk}"));
            let data = v.value(&key);
            let mut table = column![caption(clk.to_uppercase()).color(WHITE)]
                .spacing(3)
                .width(Fill);
            for line in data.lines() {
                let active = line.contains('*');
                table = table.push(caption(line.trim().to_owned()).color(if active {
                    gpu.accent()
                } else {
                    MUTED
                }));
            }
            grid = grid.push(explain(v, &key, table.into()));
        }
        body = body.push(grid);
    }
    if gpu == Radeon {
        body = body.push(tag("Clock and voltage table")).push(explain(
            v,
            "igpu.pp_od_clk_voltage",
            caption(v.value("igpu.pp_od_clk_voltage"))
                .color(WHITE)
                .into(),
        ));
    }
    body.into()
}

// Saving a single request must leave every other saved field intact. In
// particular, an invalid saved cap never prevents an independent mode edit.
fn save_request(gpu: Adapter, mode: &str, cap: &str, bounds: Bounds) -> Option<Message> {
    let has_mode = !mode.is_empty() && MODES.iter().any(|(_, key)| *key == mode);
    let has_cap = gpu == Rx && bounds.is_ok_and(|b| b.accepts(cap));
    match (has_mode, has_cap) {
        (true, true) => Some(Message::SaveGroup(gpu.group())),
        (true, false) => Some(Message::SaveOne(gpu.mode(), mode.into())),
        (false, true) => Some(Message::SaveOne(gpu.cap(), cap.into())),
        (false, false) => None,
    }
}

fn controls(v: &View<'_>, gpu: Adapter, bounds: Bounds) -> Tile {
    let mode = v.draft(&gpu.mode());
    let cap = v.draft(&gpu.cap());
    let save = if gpu.active(v) {
        save_request(gpu, mode, cap, bounds)
    } else {
        None
    };
    let mode_only = save.is_some() && !cap.is_empty() && !bounds.is_ok_and(|b| b.accepts(cap));
    let mut buttons = row![
        btn(
            if mode_only {
                "Apply mode only"
            } else {
                "Apply"
            },
            false,
            (save.is_some() && v.session.simulated() && !v.session.busy()).then_some(
                if mode_only {
                    Message::ApplyMode(gpu.group())
                } else {
                    Message::ApplyGroup(gpu.group())
                }
            )
        ),
        btn(
            if mode_only {
                "Save mode only"
            } else if v.quick {
                "Save to profile"
            } else {
                "Save active profile"
            },
            false,
            save
        ),
        btn(
            "Discard draft",
            false,
            Some(Message::LoadGroup(gpu.group()))
        ),
    ]
    .spacing(5);
    if v.quick {
        buttons = buttons.push(btn(
            "Clear draft",
            false,
            Some(Message::ClearGroup(gpu.group())),
        ));
    }
    buttons
        .push(btn("Refresh", false, Some(Message::RefreshGraphics)))
        .wrap()
        .into()
}

fn panel(v: &View<'_>, gpu: Adapter) -> Tile {
    let status = gpu.key("status");
    let runtime = v.value(&status);
    let state = match runtime.as_str() {
        "suspended" => "Sleeping",
        "active" => "Active",
        other => other,
    };
    let age = age("Runtime", v.reading(&status).map(|r| r.age));
    let available = gpu.active(v);
    let bounds = if gpu == Rx && available {
        rx_limits(
            v.string("rx.power_label"),
            v.number("rx.cap_min"),
            v.number("rx.cap_max"),
        )
    } else {
        Err("Device unavailable.")
    };
    let mut title = Row::new().align_y(Center).spacing(10);
    if !v.quick {
        title = title.push(heading(gpu.title()));
    }
    title = title.push(caption(gpu.pci())).push(space::horizontal());
    let inline = !v.quick && v.width >= 960.;
    if inline {
        title = title.push(controls(v, gpu, bounds));
    }
    title =
        title.push(caption(format!("{state} · {age}")).color(if available { MINT } else { AMBER }));
    let mut body = column![title].spacing(12);
    if !available {
        if let Some(reason) = v.problem(&status) {
            body = body.push(note(reason));
        }
        body = body.push(note(format!(
            "{} readings and new requests are paused.",
            gpu.title()
        )));
    } else if v.quick {
        body = body.push(activity(v, gpu)).push(performance(v, gpu));
        if gpu == Rx {
            body = body.push(power(v, bounds));
        }
    } else {
        // Stack the RX request under its mode choices at narrow desktop sizes.
        let separate = gpu == Rx && v.width >= 1030.;
        let facts_width = if v.width >= 1030. { 270. } else { 240. };
        let mut details = row![container(facts(v, gpu)).width(facts_width)].spacing(18);
        let mut tuning = column![performance(v, gpu)].spacing(12).width(Fill);
        if separate {
            details = details.push(container(power(v, bounds)).width(224));
        } else if gpu == Rx {
            tuning = tuning.push(power(v, bounds));
        }
        let remaining = v.width - 42. - facts_width - if separate { 242. } else { 0. };
        tuning = tuning.push(clocks(v, gpu, remaining));
        body = body.push(details.push(tuning));
    }
    if !inline {
        body = body.push(controls(v, gpu, bounds));
    }
    if v.quick && available {
        let key = "GPU details";
        body = body.push(btn(
            if v.expanded(key) {
                "Hide device details"
            } else {
                "Clocks and device details"
            },
            v.expanded(key),
            Some(Message::Fold(v.surface, key)),
        ));
        if v.expanded(key) {
            body = body.push(clocks(v, gpu, v.width - 24.)).push(facts(v, gpu));
        }
    }
    let cap = v.saved(&gpu.cap());
    if gpu == Rx && !cap.is_empty() && !bounds.is_ok_and(|b| b.accepts(cap)) {
        let why = match bounds {
            Ok(b) => b.hint(),
            Err(reason) => reason.to_owned(),
        };
        body = body.push(caption(format!("Saved cap skipped. {why}")).color(AMBER));
    }
    card(body.extend(v.saved_controls(gpu.group())))
}

pub fn view(v: &View<'_>) -> Tile {
    if v.quick {
        let key = "Quick RX";
        let selected = if v.expanded(key) { Rx } else { Radeon };
        let mut selector = Row::new().spacing(6);
        for gpu in [Radeon, Rx] {
            selector = selector.push(btn(
                gpu.title(),
                selected == gpu,
                (selected != gpu).then_some(Message::Fold(v.surface, key)),
            ));
        }
        column![selector, panel(v, selected)].spacing(8).into()
    } else {
        column![panel(v, Radeon), panel(v, Rx)].spacing(12).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_endpoints_required_and_whole_watts_checked_without_rounding() {
        for (lo, hi) in [
            (None, Some(100.)),
            (Some(80.), None),
            (Some(101.), Some(100.)),
            (Some(80.1), Some(80.999999)),
            (Some(f64::NAN), Some(120.)),
        ] {
            assert!(limits(lo, hi).is_err());
        }
        let b = limits(Some(80.000001), Some(110.999999)).unwrap();
        for bad in ["", "80", "111", "-88", "+92", "81.0", "1e2", "90 W", " 95"] {
            assert!(!b.accepts(bad));
        }
        for good in ["81", "95", "110"] {
            assert!(b.accepts(good));
        }
        assert!(limits(Some(90.), Some(90.)).unwrap().accepts("90"));
    }

    #[test]
    fn runtime_and_details_use_their_own_timestamps() {
        use std::time::Duration;
        assert_eq!(
            age("Runtime", Some(Duration::from_millis(100))),
            "Runtime · 0.1 s ago"
        );
        assert_eq!(
            age("Details", Some(Duration::from_millis(2800))),
            "Details · 2.8 s ago"
        );
        assert_eq!(age("Details", None), "Details · Pending");
    }

    #[test]
    fn unverified_raw_limits_cannot_enable_cap_edits_or_prevent_mode_saving() {
        for label in [None, Some("SoC"), Some("PPT + SoC")] {
            let b = rx_limits(label, Some(93.5), Some(128.75));
            assert!(b.is_err());
            assert!(save_request(Rx, "", "110", b).is_none());
            assert_eq!(
                save_request(Rx, "high", "110", b),
                Some(Message::SaveOne(Rx.mode(), "high".into()))
            );
        }
        assert_eq!(
            rx_limits(Some("PPT"), Some(93.5), Some(128.75)),
            Ok(Limits(94, 128))
        );
    }

    #[test]
    fn cap_only_cannot_change_mode_and_invalid_cap_cannot_block_mode() {
        let open = limits(Some(90.), Some(120.));
        let changed = limits(Some(80.), Some(100.));
        let missing = limits(None, Some(120.));
        assert!(
            matches!(save_request(Rx,"","110",open),Some(Message::SaveOne(k,s)) if k==Rx.cap() && s=="110")
        );
        assert!(
            matches!(save_request(Rx,"auto","110",open),Some(Message::SaveGroup(k)) if k==Rx.group())
        );
        for range in [changed, missing] {
            assert!(save_request(Rx, "", "110", range).is_none());
            assert!(
                matches!(save_request(Rx,"auto","110",range),Some(Message::SaveOne(k,s)) if k==Rx.mode() && s=="auto")
            );
        }
        assert!(save_request(Radeon, "", "110", open).is_none());
        for gpu in [Radeon, Rx] {
            assert!(gpu.mode().contains(gpu.pci()));
            assert!(save_request(gpu, "", "", open).is_none());
            for (name, raw) in &MODES[1..] {
                assert_eq!(mode_label(raw), *name);
                assert!(
                    matches!(save_request(gpu,raw,"",missing),Some(Message::SaveOne(k,s)) if k==gpu.mode() && s==*raw)
                );
            }
        }
    }
}
