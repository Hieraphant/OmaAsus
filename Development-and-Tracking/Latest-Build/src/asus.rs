//! ASUS controls are previews. A mode target never replaces the confirmed pair.
//! Only keyboard choices can be saved to a local profile.
use crate::{panel::*, telemetry::GpuMode};
use iced::{
    Border, Center, Fill, color,
    widget::{Column, Row, button, column, container, row, space, text},
};

fn transition(start: GpuMode, target: GpuMode) -> Vec<String> {
    // Describe the route using the telemetry planner, without simulating
    // success or recording a pending restart for a change we cannot apply.
    let mut mode = start;
    let mut steps = Vec::new();
    while let Some(step) = mode.next_step(target) {
        let (disable, mux) = step.target.pair();
        let name = step.target.label();
        let line = if step.restart_required {
            format!("Set gpu_mux_mode to {mux}. Restart, then verify {name} ({disable}, {mux}).")
        } else {
            format!(
                "Set dgpu_disable to {disable}. Verify {name} ({disable}, {mux}) without restarting."
            )
        };
        steps.push(line);
        mode = step.target;
    }
    steps
}

fn preview(start: GpuMode, target: GpuMode) -> Tile {
    let mut body = column![
        tag(format!("Preview · {} → {}", start.label(), target.label())),
        note(
            "Recheck the starting mode first. Stop if a reading is missing or changes unexpectedly."
        )
    ]
    .spacing(7);
    for (i, step) in transition(start, target).into_iter().enumerate() {
        body = body.push(text(format!("{}. {step}", i + 1)).size(13).color(WHITE));
    }
    if target == GpuMode::Integrated {
        body = body.push(
            text("Apps and external displays using the RX 7700S may be interrupted.")
                .size(13)
                .color(AMBER),
        );
    }
    body = body.push(
        row![
            btn("Apply change", false, None),
            btn("Cancel", false, Some(Message::PreviewGpu(None)))
        ]
        .spacing(5),
    );
    container(body)
        .width(Fill)
        .padding(10)
        .style(|_| box_style(BACKGROUND, LINE))
        .into()
}

fn mode_button(mode: GpuMode, current: Option<GpuMode>, compact: bool) -> Tile {
    let active = current == Some(mode);
    let devices = match (mode, compact) {
        (GpuMode::Integrated, _) => "Radeon 680M",
        (GpuMode::Hybrid, true) => "Radeon 680M\nRX 7700S",
        (GpuMode::Hybrid, false) => "Radeon 680M  +  RX 7700S",
        (GpuMode::Ultimate, _) => "RX 7700S",
    };
    let msg = current
        .filter(|&start| start != mode)
        .map(|start| Message::PreviewGpu(Some((start, mode))));
    let body = column![
        text(mode.label())
            .size(if compact { 13 } else { 15 })
            .color(if active { MINT } else { WHITE }),
        text(devices)
            .size(if compact { 11 } else { 12 })
            .color(MUTED),
    ]
    .spacing(4);
    button(body)
        .width(Fill)
        .height(if compact { 68 } else { 60 })
        .padding(if compact { [8, 7] } else { [9, 12] })
        .on_press_maybe(msg)
        .style(move |_, status| {
            let hover = status == button::Status::Hovered;
            button::Style {
                background: Some(
                    if active {
                        color!(0x1c392e)
                    } else if hover {
                        LINE
                    } else {
                        BACKGROUND
                    }
                    .into(),
                ),
                border: Border {
                    width: 1.,
                    radius: 7.into(),
                    color: if active { MINT } else { LINE },
                },
                ..Default::default()
            }
        })
        .into()
}

fn platform(v: &View<'_>, compact: bool) -> Tile {
    let current = v.store.gpu_mode(v.now, v.demand);
    let stale = |key: &str| v.reading(key).is_some_and(|r| r.stale);
    let unknown = |key: &str| {
        if stale(key) {
            "Unknown · stale"
        } else {
            "Unknown"
        }
    };
    let summary = current.map_or_else(
        || unknown("asus.gpu_mode").to_owned(),
        |m| {
            let (disable, mux) = m.pair();
            format!("{} · ({disable}, {mux})", m.label())
        },
    );
    let mut choices = Row::new().spacing(if compact { 5 } else { 9 });
    for mode in GpuMode::ALL {
        choices = choices.push(mode_button(mode, current, compact));
    }
    let mut body = column![
        row![
            heading("ASUS platform"),
            space::horizontal(),
            btn("Refresh", false, Some(Message::RefreshAsus))
        ]
        .align_y(Center),
        row![
            tag("GPU Mode"),
            space::horizontal(),
            caption(summary).color(if current.is_some() { MINT } else { AMBER })
        ]
        .align_y(Center),
        choices
    ]
    .spacing(10);
    if let Some((start, target)) = v.session.gpu_preview
        && current == Some(start)
        && start != target
    {
        body = body.push(preview(start, target));
    } else if current.is_none() {
        body = body.push(note(
            "Refresh to confirm the firmware pair before previewing a change.",
        ));
    } else {
        body = body.push(note(
            "Choose another mode to preview the steps. The highlighted mode comes from firmware.",
        ));
    }

    let sag = v.string("asus.sag").unwrap_or_else(|| unknown("asus.sag"));
    let info = row![
        column![
            text("Smart Access Graphics").size(13).color(WHITE),
            note("BIOS · Read only")
        ]
        .spacing(3),
        space::horizontal(),
        caption(sag).color(if sag.starts_with("Unknown") {
            AMBER
        } else {
            MINT
        })
    ]
    .spacing(6)
    .align_y(Center);
    let od = v.number("asus.panel_od");
    let mut overdrive = row![
        text("Panel Overdrive").size(13).color(WHITE),
        space::horizontal()
    ]
    .align_y(Center)
    .spacing(5);
    if od.is_none() {
        overdrive = overdrive.push(note(unknown("asus.panel_od")));
    }
    overdrive =
        overdrive
            .push(btn("Off", od == Some(0.), None))
            .push(btn("On", od == Some(1.), None));
    if compact {
        body = body.push(info).push(overdrive);
    } else {
        body = body.push(
            row![
                container(info).width(Fill),
                container(overdrive).width(Fill)
            ]
            .spacing(38)
            .align_y(Center),
        );
    }
    card(body)
}

#[derive(Clone, Copy)]
struct Setting {
    label: &'static str,
    key: &'static str,
    reading: &'static str,
    options: &'static [(u8, &'static str)],
}
const BRIGHTNESS: Setting = Setting {
    label: "Brightness",
    key: "Keyboard · Brightness",
    reading: "keyboard.brightness",
    options: &[(0, "Off"), (1, "Low"), (2, "Med"), (3, "High")],
};
const EFFECT: Setting = Setting {
    label: "Effect",
    key: "Keyboard · Effect",
    reading: "keyboard.effect",
    options: &[(0, "Off"), (1, "Breathing"), (10, "Strobing")],
};
const SPEED: Setting = Setting {
    label: "Speed",
    key: "Keyboard · Speed",
    reading: "keyboard.speed",
    options: &[(0, "Slow"), (1, "Medium"), (2, "Fast")],
};
const LIGHTING: [Setting; 3] = [BRIGHTNESS, EFFECT, SPEED];

impl Setting {
    fn confirmed(self, v: &View<'_>) -> Option<(u8, &'static str)> {
        let number = v.number(self.reading)?;
        self.options
            .iter()
            .copied()
            .find(|&(code, _)| number == f64::from(code))
    }
    fn choice(self, v: &View<'_>) -> Option<(u8, &'static str)> {
        let draft = v.draft(self.key);
        if draft.is_empty() {
            return self.confirmed(v);
        }
        self.options
            .iter()
            .copied()
            .find(|&(_, name)| name == draft)
    }
    fn controls(self, v: &View<'_>) -> Tile {
        let selected = self.choice(v);
        let live = self
            .confirmed(v)
            .map_or_else(|| v.value(self.reading), |(_, s)| s.to_owned());
        let mut options = Row::new().spacing(4);
        for &(value, name) in self.options {
            let supported = self.key != BRIGHTNESS.key
                || v.number("keyboard.max_brightness")
                    .is_none_or(|max| f64::from(value) <= max);
            options = options.push(btn(
                name,
                selected == Some((value, name)),
                supported.then(|| Message::Edit(self.key.into(), name.into())),
            ));
        }
        column![
            row![
                tag(self.label),
                space::horizontal(),
                note(format!("Live · {live}"))
            ]
            .spacing(5)
            .align_y(Center),
            options
        ]
        .spacing(5)
        .into()
    }
}

fn animation(effect: Option<u8>, speed: Option<u8>) -> String {
    match (effect, speed) {
        (Some(e), Some(s)) => format!("kbd_rgb_mode   0 {e} 0 0 0 {s}"),
        (None, Some(_)) => "Choose an effect to use this speed.".into(),
        (Some(_), None) => "Choose an animation speed.".into(),
        (None, None) => "Effect and speed are unknown.".into(),
    }
}

fn keyboard(v: &View<'_>, compact: bool) -> Tile {
    let mut controls = Column::new().spacing(12);
    let mut saved = Vec::new();
    let mut selected = Vec::new();
    for setting in LIGHTING {
        controls = controls.push(setting.controls(v));
        if let Some((_, name)) = setting.choice(v) {
            selected.push((setting.key.to_owned(), name.to_owned()));
        }
        if !v.saved(setting.key).is_empty() {
            saved.push(format!("{} · {}", setting.label, v.saved(setting.key)));
        }
    }
    controls = controls.push(
        row![
            btn(
                "Save to profile",
                false,
                (!selected.is_empty()).then_some(Message::SaveKeyboard(selected))
            ),
            btn(
                "Clear draft",
                false,
                Some(Message::ClearGroup("Keyboard · "))
            )
        ]
        .spacing(6),
    );
    let [brightness, effect, speed] = LIGHTING.map(|setting| setting.choice(v).map(|pair| pair.0));
    let persistence = match v.number("keyboard.persistence") {
        Some(0.) => "Temporary".to_string(),
        Some(1.) => "Saved to firmware".to_string(),
        _ => v.value("keyboard.persistence"),
    };
    let mut details = column![
        tag("Request preview"),
        caption(brightness.map_or_else(
            || "Brightness unspecified".into(),
            |n| format!("brightness     {n}")
        ))
        .color(WHITE),
        caption(animation(effect, speed)).color(WHITE),
    ]
    .spacing(8);
    if brightness == Some(0) {
        details = details.push(note("Backlight off. Effect and speed stay selected."));
    } else if effect == Some(0) {
        details = details.push(note("Effect off keeps the backlight steady."));
    }
    details = details
        .push(note(format!("Firmware persistence · {persistence}")))
        .push(tag(format!("Saved · {}", v.profile())))
        .push(note(if saved.is_empty() {
            "No keyboard settings saved.".to_owned()
        } else {
            saved.join("   /   ")
        }))
        .push(note(
            "Selections stay local. Saving makes no hardware request.",
        ));
    let preview = container(details)
        .padding(12)
        .width(Fill)
        .style(|_| box_style(BACKGROUND, LINE));
    let body = column![heading("Keyboard Lighting")].spacing(13);
    if compact {
        card(body.push(controls).push(preview))
    } else {
        card(body.push(row![container(controls).width(Fill), preview].spacing(26)))
    }
}

pub fn view(v: &View<'_>) -> Tile {
    let compact = v.quick || v.width < 735.;
    column![platform(v, compact), keyboard(v, compact)]
        .spacing(if compact { 7 } else { 10 })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restart_precedes_final_disable_and_hybrid_is_verified() {
        use GpuMode::*;
        let steps = transition(Ultimate, Integrated);
        assert_eq!(steps.len(), 2);
        assert!(steps[0].contains("Restart, then verify Hybrid (0, 1)"));
        assert!(steps[1].contains("dgpu_disable to 1"));
        let steps = transition(Integrated, Ultimate);
        assert!(steps[0].contains("dgpu_disable to 0"));
        assert!(steps[1].contains("Restart, then verify Ultimate (0, 0)"));
        assert!(transition(Hybrid, Hybrid).is_empty());
    }
    #[test]
    fn unknown_effect_or_speed_never_creates_a_packet() {
        assert!(!animation(None, Some(2)).contains("kbd_rgb_mode"));
        assert!(!animation(Some(1), None).contains("kbd_rgb_mode"));
        assert_eq!(animation(Some(10), Some(2)), "kbd_rgb_mode   0 10 0 0 0 2");
        assert_eq!(animation(Some(0), Some(0)), "kbd_rgb_mode   0 0 0 0 0 0");
    }
}
