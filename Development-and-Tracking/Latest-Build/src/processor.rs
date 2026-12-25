//! One shared CPU and RyzenAdj editor. Live readings never seed a draft. CPU
//! changes and power requests are separate groups, even across the two windows.
use crate::{
    dashboard::plot::{Scale, chart},
    panel::*,
};
use iced::{
    Border, Center, Fill, Font,
    widget::{
        Grid, Row, column, container, progress_bar, row, slider, space, text, text_input, toggler,
    },
};

const CPU: &str = "CPU · ";
const POWER: &str = "RyzenAdj · ";
const GOV: &str = "CPU · Governor";
const EPP: &str = "CPU · EPP";
const BOOST: &str = "CPU · Core boost";
const SMT: &str = "CPU · SMT";
const FLOOR: &str = "CPU · Frequency floor (MHz)";
const CEILING: &str = "CPU · Frequency ceiling (MHz)";
const MODE: &str = "RyzenAdj · Performance mode";

fn grid(items: impl IntoIterator<Item = Tile>, columns: usize, gap: u32) -> Tile {
    // Keep one child per setting in stable source order. Nested rows would
    // reuse the focused cell for a different input when the column count changes.
    Grid::with_children(items)
        .columns(columns)
        .height(iced::Shrink)
        .spacing(gap)
        .into()
}

fn info(v: &View<'_>, label: &str, key: &str, unit: &str, places: usize) -> Tile {
    let (size, ink, val) = match v.number(key) {
        Some(x) => (
            17,
            if key.starts_with("apu.") { AMBER } else { MINT },
            format!("{x:.places$} {unit}"),
        ),
        None => (12, MUTED, v.value(key)),
    };
    explain(
        v,
        key,
        column![
            tag(label),
            text(val).size(size).color(ink).font(Font::MONOSPACE)
        ]
        .spacing(4)
        .into(),
    )
}

fn identity(v: &View<'_>, core: &str) -> Tile {
    let summary = column![
        heading(v.value("cpu.model")),
        note(format!(
            "{} cores   ·   {} threads   ·   {}   ·   amd-pstate {}",
            v.value("cpu.cores"),
            v.value("cpu.threads"),
            v.value(&format!("{core}.driver")),
            v.value("cpu.pstate")
        ))
    ]
    .spacing(5);
    let readings = grid(
        [
            info(v, "Tctl", "cpu.tctl", "°C", 1),
            info(v, "Fastest core", "cpu.fastest", "MHz", 0),
            info(v, "Load", "cpu.load", "%", 0),
        ],
        3,
        5,
    );
    if v.width >= 855. {
        card(
            row![summary, container(readings).width(350)]
                .spacing(12)
                .align_y(Center),
        )
    } else {
        card(column![summary, readings].spacing(10))
    }
}

fn core_ids(v: &View<'_>) -> Vec<u32> {
    let mut ids: Vec<_> = v
        .store
        .keys()
        .filter_map(|k| {
            k.strip_prefix("cpu.core.")?
                .strip_suffix(".mhz")?
                .parse::<u32>()
                .ok()
        })
        .collect();
    ids.sort_unstable();
    ids
}

fn cores(v: &View<'_>, ids: &[u32], width: f32) -> Tile {
    let block = column![
        row![
            heading("Cores"),
            space::horizontal(),
            note("★ Preferred   ·   MHz   ·   Load")
        ]
        .align_y(Center)
    ]
    .spacing(9);
    if ids.is_empty() {
        return block.push(note("Core readings unavailable")).into();
    }
    let cells = ids.iter().map(|i| {
        let base = format!("cpu.core.{i}");
        let preferred = v.string(&format!("{base}.preferred")) == Some("Yes");
        let freq = format!("{base}.mhz");
        let load = format!("{base}.load");
        let mut tile =
            column![
                caption(format!("C{i:02}{}", if preferred { " ★" } else { "" }))
                    .color(if preferred { MINT } else { MUTED })
            ]
            .spacing(3);
        tile = if let Some(mhz) = v.number(&freq) {
            tile.push(
                text(format!("{mhz:.0}"))
                    .font(Font::MONOSPACE)
                    .size(14)
                    .color(WHITE),
            )
        } else {
            tile.push(caption(v.value(&freq)).size(10))
        };
        if let Some(load) = v.number(&load) {
            tile.push(progress_bar(0.0..=100.0, load as f32).girth(4).style(|_| {
                progress_bar::Style {
                    background: LINE.into(),
                    bar: MINT.into(),
                    border: Border::default().rounded(2),
                }
            }))
            .into()
        } else {
            tile.push(caption(v.value(&load)).size(10)).into()
        }
    });
    block
        .push(grid(
            cells,
            if width >= 680. {
                8
            } else if width >= 332. {
                4
            } else {
                3
            },
            9,
        ))
        .into()
}

fn edit(key: &str, value: &str) -> Message {
    Message::Edit(key.into(), value.into())
}
fn selected<'a>(v: &'a View<'_>, key: &str, current: &'a str) -> &'a str {
    let draft = v.draft(key);
    if draft.is_empty() { current } else { draft }
}

fn choice(v: &View<'_>, key: &str, current: &str, options: &[(&str, &str)], enabled: bool) -> Tile {
    let value = selected(v, key, current);
    let mut buttons = Row::new().spacing(4);
    for &(label, raw) in options {
        let active = if raw == "Custom" {
            value.starts_with(raw) || value.parse::<u8>().is_ok()
        } else {
            raw == value
        };
        // The live governor can already be Powersave while the saved one
        // is Performance. Selecting it must allow an explicit replacement.
        let saved = v.saved(key);
        let next = if raw == current && (saved.is_empty() || saved == current) {
            ""
        } else if raw == "Custom" && value.starts_with(raw) {
            value
        } else {
            raw
        };
        buttons = buttons.push(btn(label, active, enabled.then(|| edit(key, next))));
    }
    buttons.wrap().into()
}

fn switch(v: &View<'_>, key: &'static str, name: &str, live: &str) -> Tile {
    let active = selected(v, key, live) == "On";
    let clear = active != (live == "On");
    let mut item = column![note(format!("{name}  ·  {live}"))].spacing(4);
    if matches!(live, "On" | "Off") {
        item = item.push(
            toggler(active)
                .size(18)
                .on_toggle(move |_| {
                    edit(
                        key,
                        if clear {
                            ""
                        } else if active {
                            "Off"
                        } else {
                            "On"
                        },
                    )
                })
                .style(move |theme, status| toggler::Style {
                    background: if active { MINT } else { LINE }.into(),
                    foreground: if active { BACKGROUND } else { WHITE }.into(),
                    ..toggler::default(theme, status)
                }),
        );
    }
    item.into()
}

fn range(min: Option<f64>, max: Option<f64>) -> Option<(u32, u32)> {
    // Never expand the hardware range when kHz are fractional in MHz.
    let (lo, hi) = (min?.ceil(), max?.floor());
    (lo > 0. && hi <= u32::MAX as f64 && lo < hi).then_some((lo as u32, hi as u32))
}

fn frequency_error(
    driver: [Option<f64>; 2],
    live: [Option<f64>; 2],
    draft: [&str; 2],
    saved: [&str; 2],
) -> Option<String> {
    // Incomplete frequency samples never block independent governor, EPP,
    // SMT or boost edits. A partial frequency edit still needs the other end.
    if draft == ["", ""] {
        return None;
    }
    let [Some(min), Some(max)] = driver else {
        return Some("Driver frequency range unavailable.".into());
    };
    let Some((lo, hi)) = range(Some(min), Some(max)) else {
        return Some("Driver frequency range unavailable.".into());
    };
    let [Some(floor), Some(ceiling)] = live else {
        return Some("Both current frequency limits are required.".into());
    };
    let mut limits = [floor, ceiling];
    for ((value, raw), old) in limits.iter_mut().zip(draft).zip(saved) {
        if !raw.is_empty() {
            let Some(n) = raw
                .parse::<u32>()
                .ok()
                .filter(|n| raw.bytes().all(|b| b.is_ascii_digit()) && (lo..=hi).contains(n))
            else {
                return Some(format!("Enter whole MHz from {lo} to {hi}."));
            };
            *value = f64::from(n);
        } else if !(min..=max).contains(value) {
            // Compare a live kHz reading before rounding to whole MHz.
            return Some("The other frequency limit is outside the driver range.".into());
        } else if !old.is_empty() && !old.parse::<u32>().is_ok_and(|n| (lo..=hi).contains(&n)) {
            return Some("Adjust or clear the saved limit outside the driver range.".into());
        }
    }
    let [low, high] = limits;
    (low > high).then(|| format!("Floor {low} MHz exceeds ceiling {high} MHz."))
}

fn frequency(
    key: &'static str,
    live: String,
    current: Option<f64>,
    bounds: Option<(u32, u32)>,
    draft: &str,
) -> Tile {
    let label = key.trim_start_matches(CPU).trim_end_matches(" (MHz)");
    let (Some((lo, hi)), Some(n)) = (bounds, current) else {
        let mut field = column![split(label, live), note("Adjustment unavailable")].spacing(3);
        if !draft.is_empty() {
            field = field.push(caption(format!("Draft  {draft} MHz")).color(AMBER));
        }
        return field.into();
    };
    let position = draft.parse().unwrap_or(n.round() as u32);
    // Keep the slider in the same slot for the whole pointer gesture,
    // including the first movement and crossing back through the live value.
    column![
        row![
            note(label),
            space::horizontal(),
            caption(live),
            text_input("Draft", draft)
                .size(12)
                .padding(4)
                .width(68)
                .style(crate::ui::field)
                .on_input(move |s| Message::Edit(key.into(), s)),
            note("MHz")
        ]
        .spacing(5)
        .align_y(Center),
        slider(lo..=hi, position, move |x| {
            Message::Edit(
                key.into(),
                if f64::from(x) == n {
                    String::new()
                } else {
                    x.to_string()
                },
            )
        })
        .height(16)
        .style(crate::ui::rail)
    ]
    .spacing(3)
    .into()
}

const DETAILS: &str = "Core readings and temperature history";

fn controls(v: &View<'_>, core: &str, ids: &[u32], width: f32) -> Tile {
    let read = |key: &str| v.value(&format!("{core}.{key}"));
    let gov = read("governor");
    let epp = read("epp");
    let allow = selected(v, GOV, &gov) == "powersave";
    let mut body = column![
        heading("Power & scheduling"),
        split("Governor", &gov),
        choice(
            v,
            GOV,
            &gov,
            &[("Performance", "performance"), ("Powersave", "powersave")],
            true
        ),
        split("Energy performance preference", &epp),
        choice(
            v,
            EPP,
            &epp,
            &[
                ("Default", "default"),
                ("Performance", "performance"),
                ("Balance → performance", "balance_performance"),
                ("Balance → power", "balance_power"),
                ("Power", "power"),
                ("Custom", "Custom")
            ],
            allow
        )
    ]
    .spacing(9);
    let mut issue = None;
    if !allow {
        body = body.push(note("Choose Powersave to adjust EPP."));
        if !v.draft(EPP).is_empty() {
            issue = Some("Choose Powersave or revert the EPP request.");
        }
    } else if let Some(custom) = v.draft(EPP).strip_prefix("Custom") {
        let raw = custom.trim();
        if raw.parse::<u8>().is_err() || !raw.bytes().all(|b| b.is_ascii_digit()) {
            issue = Some("Enter an EPP from 0 to 255.")
        }
        body = body.push(
            row![
                note("Custom EPP"),
                text_input("0–255", raw)
                    .style(crate::ui::field)
                    .size(13)
                    .on_input(|s| edit(EPP, &format!("Custom {s}")))
                    .width(98)
            ]
            .align_y(Center)
            .spacing(10),
        );
    }
    let boost = match v.number(&format!("{core}.boost")) {
        Some(1.) => "On".into(),
        Some(0.) => "Off".into(),
        _ => read("boost"),
    };
    let smt = match v.string("cpu.smt") {
        Some("on") => "On".into(),
        Some("off") => "Off".into(),
        _ => v.value("cpu.smt"),
    };
    let num = |name: &str| v.number(&format!("{core}.{name}"));
    let driver = [num("min_supported"), num("max_supported")];
    let bounds = range(driver[0], driver[1]);
    let live = [num("min"), num("max")];
    // Applying manual changes checks the live pair only. A saved override
    // can conflict with the proposed profile update without blocking Apply.
    let draft = [v.draft(FLOOR), v.draft(CEILING)];
    let apply_issue = issue
        .map(String::from)
        .or_else(|| frequency_error(driver, live, draft, ["", ""]));
    let save_issue = apply_issue
        .clone()
        .or_else(|| frequency_error(driver, live, draft, [v.saved(FLOOR), v.saved(CEILING)]))
        .or_else(|| v.session.profiles.current().cpu_conflict());
    // EPP details change independently in either window. Keep the two
    // frequency inputs at fixed sibling indices when those details change.
    body = column![body]
        .spacing(9)
        .push(grid(
            [
                switch(v, BOOST, "Core boost", &boost),
                switch(v, SMT, "SMT (threads)", &smt),
            ],
            2,
            8,
        ))
        .push(frequency(
            CEILING,
            read("max"),
            live[1],
            bounds,
            v.draft(CEILING),
        ))
        .push(frequency(
            FLOOR,
            read("min"),
            live[0],
            bounds,
            v.draft(FLOOR),
        ));
    if !v.quick {
        body = body.push(cores(v, ids, width));
    }
    if let Some(problem) = save_issue.as_ref() {
        body = body.push(text(problem.clone()).size(12).color(AMBER));
    }
    let keys = [GOV, EPP, BOOST, SMT, FLOOR, CEILING];
    for key in keys {
        if let Some(reason) = v.session.issue_for(key) {
            let label = key.trim_start_matches(CPU);
            body = body.push(text(format!("{label} · {reason}")).size(12).color(AMBER));
        }
    }
    let changes = keys.iter().any(|key| !v.draft(key).is_empty());
    body = body.push(
        row![
            btn(
                "Apply",
                false,
                (changes && apply_issue.is_none() && v.session.simulated() && !v.session.busy())
                    .then_some(Message::ApplyGroup(CPU))
            ),
            btn("Revert", false, changes.then_some(Message::ClearGroup(CPU))),
            btn(
                "Save into active profile",
                false,
                ((changes || v.session.just_applied_cpu()) && save_issue.is_none())
                    .then_some(Message::SaveGroup(CPU))
            )
        ]
        .spacing(5)
        .wrap(),
    );
    body = body.extend(v.saved_controls(CPU));
    if v.quick {
        let open = v.expanded(DETAILS);
        body = body.push(btn(DETAILS, open, Some(Message::Fold(v.surface, DETAILS))));
        if open {
            body = body.push(cores(v, ids, width));
        }
    }
    card(body)
}

// The eleven public report pairs share one naming convention. The two PM
// constants and STT minimum each have a single readback. PROCHOT has none.
struct Setting {
    name: &'static str,
    unit: &'static str,
    source: &'static str,
    paired: bool,
}
impl Setting {
    const fn new(
        name: &'static str,
        unit: &'static str,
        source: &'static str,
        paired: bool,
    ) -> Self {
        Self {
            name,
            unit,
            source,
            paired,
        }
    }
    fn key(&self) -> String {
        format!("{POWER}{} ({})", self.name, self.unit)
    }
    fn limit(&self) -> String {
        if self.paired {
            format!("{}.limit", self.source)
        } else {
            self.source.into()
        }
    }

    fn tile(&self, v: &View<'_>) -> Tile {
        let key = self.key();
        let draft = v.draft(&key);
        let error = native(draft, self.unit).err();
        let outcome = v.session.issue_for(&key);
        let input = text_input("Unmanaged", draft)
            .size(12)
            .padding(6)
            .on_input(move |s| Message::Edit(key.clone(), s))
            .style(move |theme, status| {
                let mut style = crate::ui::field(theme, status);
                if error.is_some() {
                    style.border.color = AMBER;
                }
                style
            });
        let mut block = column![
            text(self.name).size(13).color(WHITE),
            row![input, caption(self.unit)].align_y(Center).spacing(5)
        ]
        .spacing(5);
        if !self.source.is_empty() {
            block = block.push(readback(v, &self.limit(), false));
            if self.paired {
                block = block.push(readback(v, &format!("{}.value", self.source), true));
            } else if self.source == "apu.stapm_time" {
                block = block.push(caption("1 s with STT active").size(10));
            }
        } else {
            block = block.push(note("No readback · unverified"));
        }
        if let Some(error) = error {
            block = block.push(text(error).color(AMBER).size(11));
        }
        if let Some(reason) = outcome {
            block = block.push(text(reason).color(AMBER).size(11));
        }
        container(block)
            .width(Fill)
            .padding(7)
            .style(|_| box_style(PANEL, LINE))
            .into()
    }
}

const SETTINGS: [Setting; 15] = [
    Setting::new("STAPM", "W", "apu.stapm", true),
    Setting::new("PPT fast", "W", "apu.fast", true),
    Setting::new("PPT slow", "W", "apu.slow", true),
    Setting::new("APU slow", "W", "apu.apu", true),
    Setting::new("Skin control power", "W", "apu.stt_min", false),
    Setting::new("STAPM time", "s", "apu.stapm_time", false),
    Setting::new("Slow time", "s", "apu.slow_time", false),
    Setting::new("Core temperature", "°C", "apu.core", true),
    Setting::new("APU skin", "°C", "apu.skin_apu", true),
    Setting::new("dGPU skin", "°C", "apu.skin_dgpu", true),
    Setting::new("CPU sustained · TDC", "A", "apu.tdc_vdd", true),
    Setting::new("SoC sustained · TDC", "A", "apu.tdc_soc", true),
    Setting::new("CPU peak · EDC", "A", "apu.edc_vdd", true),
    Setting::new("SoC peak · EDC", "A", "apu.edc_soc", true),
    Setting::new("PROCHOT recovery", "raw", "", false),
];

// Check exact integer milliunits without floating point rounding. RyzenAdj
// reserves u32::MAX for an unset value. An explicit zero is still a request.
fn native(raw: &str, unit: &str) -> Result<Option<u32>, &'static str> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let (whole, frac) = raw.split_once('.').unwrap_or((raw, ""));
    if (whole.is_empty() && frac.is_empty())
        || !whole
            .bytes()
            .chain(frac.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Err("Use a nonnegative number");
    }
    let frac = frac.trim_end_matches('0');
    let milli = matches!(unit, "W" | "A");
    if !milli && !frac.is_empty() {
        return Err("Whole numbers only");
    }
    if frac.len() > 3 {
        return Err("Up to 3 decimal places");
    }
    let digits = if milli {
        format!("{whole}{frac:0<3}")
    } else if whole.is_empty() {
        "0".into()
    } else {
        whole.to_owned()
    };
    digits
        .parse::<u32>()
        .ok()
        .filter(|&n| n < u32::MAX)
        .map(Some)
        .ok_or("Outside command range")
}

fn readback(v: &View<'_>, key: &str, live: bool) -> Tile {
    let Some(r) = v.reading(key) else {
        return note("Unavailable");
    };
    let ink = if live { MINT } else { WHITE };
    let (val, color) = match v.number(key) {
        Some(x) => (format!("{x:.3}"), ink),
        None => (v.value(key), if r.stale { AMBER } else { MUTED }),
    };
    explain(
        v,
        key,
        row![
            caption(r.field.label.clone())
                .size(10)
                .color(if live { MINT } else { MUTED }),
            space::horizontal(),
            caption(val).size(10).color(color)
        ]
        .spacing(3)
        .into(),
    )
}

fn apu(v: &View<'_>, width: f32) -> Tile {
    let (stamp, color) = match v.store.apu_age(v.now, v.demand) {
        Some((age, stale)) => (
            format!(
                "RyzenAdj · {} s ago{}",
                age.as_secs(),
                if stale { " · Stale" } else { "" }
            ),
            if stale { AMBER } else { MUTED },
        ),
        None => ("RyzenAdj unavailable".into(), MUTED),
    };
    let summary = grid(
        [
            info(v, "CPU core", "apu.core.value", "°C", 1),
            info(v, "Package power", "apu.fast.value", "W", 1),
            info(v, "Sustained limit", "apu.stapm.limit", "W", 1),
            info(v, "APU skin", "apu.skin_apu.value", "°C", 1),
            info(v, "dGPU skin", "apu.skin_dgpu.value", "°C", 1),
        ],
        if width > 610. {
            5
        } else if width > 355. {
            3
        } else {
            2
        },
        8,
    );
    let mode = v.draft(MODE);
    let option = |name: &str| {
        btn(
            name,
            name == mode,
            Some(edit(MODE, if name == mode { "" } else { name })),
        )
    };
    let block = column![
        row![
            heading("APU telemetry"),
            space::horizontal(),
            caption(stamp).color(color)
        ]
        .align_y(Center),
        summary,
        row![
            tag("RyzenAdj mode"),
            option("Power saving"),
            option("Max performance"),
            note(if mode.is_empty() {
                "Optional · No readback"
            } else {
                "Requested · No readback · Select again to clear"
            })
        ]
        .align_y(Center)
        .spacing(7)
        .wrap()
    ]
    .spacing(11);
    card(
        block.extend(
            v.session
                .issue_for(MODE)
                .map(|reason| caption(reason).color(AMBER).into()),
        ),
    )
}

fn power(v: &View<'_>, width: f32) -> Tile {
    let valid = (!v.draft(MODE).is_empty()
        || SETTINGS.iter().any(|s| !v.draft(&s.key()).is_empty()))
        && SETTINGS
            .iter()
            .all(|s| native(v.draft(&s.key()), s.unit).is_ok());
    let actions = row![
        btn(
            "Apply requested values",
            false,
            (valid && v.session.simulated() && !v.session.busy())
                .then_some(Message::ApplyGroup(POWER))
        ),
        btn(
            "Save into profile",
            false,
            valid.then_some(Message::SaveGroup(POWER))
        ),
        btn("Load profile draft", false, Some(Message::LoadGroup(POWER))),
        btn("Clear draft", false, Some(Message::ClearGroup(POWER)))
    ]
    .spacing(5)
    .wrap();
    card(column![
        row![heading("Power & thermals"),space::horizontal(),caption(v.profile())].align_y(Center),
        actions,
        note("Blank fields leave settings unchanged.   LIMIT = reported setting   ·   VALUE = live reading"),
        power_grid(v,width),
    ].extend(v.saved_controls(POWER)).spacing(9))
}

fn power_grid(v: &View<'_>, width: f32) -> Tile {
    let columns = if width >= 840. {
        5
    } else if width >= 508. {
        3
    } else if width >= 310. {
        2
    } else {
        1
    };
    grid(SETTINGS.iter().map(|setting| setting.tile(v)), columns, 5)
}

pub fn view(v: &View<'_>) -> Tile {
    let ids = core_ids(v);
    let core = format!("cpu.core.{}", ids.first().copied().unwrap_or_default());
    let wide = !v.quick && v.width >= 1000.;
    let left = if wide {
        (v.width * 0.34).clamp(370., 565.)
    } else {
        v.width
    };
    let right = if wide { v.width - left - 10. } else { v.width };
    let cpu = controls(v, &core, &ids, left - 24.);
    let plot = (!v.quick || v.expanded(DETAILS)).then(|| {
        card(
            column![
                row![
                    tag("Package temperature"),
                    space::horizontal(),
                    caption(format!("k10temp · Tctl   {}", v.value("cpu.tctl")))
                ]
                .align_y(Center),
                chart(
                    v.store,
                    &[("cpu.tctl", MINT)],
                    Scale::Temperature,
                    if v.quick { 72. } else { 110. }
                )
            ]
            .spacing(6),
        )
    });
    let thermal = column![plot, apu(v, right - 24.), power(v, right - 24.)].spacing(10);
    let body: Tile = if wide {
        row![container(cpu).width(left), thermal].spacing(10).into()
    } else {
        column![cpu, thermal].spacing(10).into()
    };
    column![identity(v, &core), body].spacing(10).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits_follow_driver_and_never_round_outward() {
        assert_eq!(range(Some(400.5), Some(4830.9)), Some((401, 4830)));
        assert_eq!(range(None, Some(4830.)), None);
        assert_eq!(range(Some(0.), Some(4830.)), None);
        assert_eq!(range(Some(4830.), Some(4830.)), None);
        assert_eq!(range(Some(4830.), Some(400.)), None);
    }
    #[test]
    fn check_live_frequency_limits_only_for_frequency_edits() {
        let bounds = [Some(400.), Some(4750.)];
        let live = bounds;
        let empty = ["", ""];
        let absent = [None, None];
        let one = ["4200", ""];
        let other = ["", "3000"];
        let below = [Some(100.), live[1]];
        let fractional = [Some(400.5), Some(4750.4)];
        assert!(frequency_error(bounds, live, one, empty).is_none());
        assert!(frequency_error(bounds, live, ["4200", "3000"], empty).is_some());
        assert!(frequency_error(bounds, [None, live[1]], other, empty).is_some());
        assert!(frequency_error(bounds, [live[0], None], one, empty).is_some());
        assert!(frequency_error(absent, live, one, empty).is_some());
        assert!(frequency_error(absent, [Some(4200.), Some(3000.)], empty, empty).is_none());
        assert!(frequency_error(bounds, below, other, empty).is_some());
        assert!(frequency_error(bounds, live, other, ["100", ""]).is_some());
        assert!(frequency_error(fractional, fractional, other, empty).is_none());
        assert!(frequency_error(fractional, fractional, one, empty).is_none());
        for raw in ["-1", "0", "4751", "2.4", "abc", "+3000", "399"] {
            assert!(
                frequency_error(bounds, live, [raw, ""], empty).is_some(),
                "{raw}"
            );
        }
    }

    #[test]
    fn exact_requests_reserve_the_unset_sentinel() {
        assert_eq!(native(" ", "W"), Ok(None));
        assert_eq!(native("0", "s"), Ok(Some(0)));
        assert_eq!(native("42.0150", "W"), Ok(Some(42015)));
        assert_eq!(native(".001", "A"), Ok(Some(1)));
        assert_eq!(native("4294967.294", "W"), Ok(Some(u32::MAX - 1)));
        for (raw, unit) in [
            ("0.0001", "A"),
            ("4294967.295", "W"),
            ("4294967295", "raw"),
            ("1.2", "s"),
            ("-1", "W"),
            ("nan", "A"),
            ("1e3", "W"),
            ("1..0", "W"),
            (".", "°C"),
        ] {
            assert!(native(raw, unit).is_err(), "{raw}");
        }
    }
    #[test]
    fn power_fields_are_distinct_and_do_not_overlap_cpu() {
        use std::collections::BTreeSet;
        let keys: BTreeSet<_> = SETTINGS.iter().map(Setting::key).collect();
        assert_eq!(keys.len(), 15);
        assert!(
            keys.iter()
                .all(|key| key.starts_with(POWER) && !key.starts_with(CPU) && key != MODE)
        );
        assert_eq!(SETTINGS.iter().filter(|s| s.paired).count(), 11);
        assert_eq!(SETTINGS.iter().filter(|s| s.source.is_empty()).count(), 1);
    }
}

#[cfg(test)]
mod interactions;
