//! Simulated commands and read-only previews share a single confirmed mode.
//! Targets and pending restarts never replace the firmware readback.
use crate::{panel::*, telemetry::GpuMode};
use iced::{
    Border, Center, Fill, color,
    widget::{Column, Row, button, column, container, row, space, text},
};

fn transition(start: GpuMode, target: GpuMode) -> Vec<String> {
    // Previewing a route must never change simulation or restart state.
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

fn preview(start: GpuMode, target: GpuMode, ready: bool) -> Tile {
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
            btn(
                "Apply change",
                false,
                ready.then_some(Message::ApplyGpu(start, target))
            ),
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

fn preview_request(current: Option<GpuMode>, target: GpuMode, blocked: bool) -> Option<Message> {
    current
        .filter(|&start| !blocked && start != target)
        .map(|start| Message::PreviewGpu(Some((start, target))))
}

fn mode_button(mode: GpuMode, current: Option<GpuMode>, compact: bool, blocked: bool) -> Tile {
    let active = current == Some(mode);
    let devices = match (mode, compact) {
        (GpuMode::Integrated, _) => "Radeon 680M",
        (GpuMode::Hybrid, true) => "Radeon 680M\nRX 7700S",
        (GpuMode::Hybrid, false) => "Radeon 680M  +  RX 7700S",
        (GpuMode::Ultimate, _) => "RX 7700S",
    };
    let msg = preview_request(current, mode, blocked);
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
    let ready = v.session.simulated() && !v.session.busy();
    let pending = v.session.pending_restart();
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
        choices = choices.push(mode_button(
            mode,
            current,
            compact,
            pending.is_some() || v.session.busy(),
        ));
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
    if let Some(reason) = pending {
        body = body.push(caption(reason).color(AMBER)).push(btn(
            "Simulate restart",
            false,
            ready.then_some(Message::Restart),
        ));
    } else if let Some((start, target)) = v.session.gpu_preview
        && current == Some(start)
        && start != target
    {
        body = body.push(preview(start, target, ready));
    } else if current.is_none() {
        body = body.push(note(
            "Refresh to confirm the firmware pair before previewing a change.",
        ));
    } else {
        body = body.push(note(
            "Choose another mode to preview the steps. The highlighted mode comes from firmware.",
        ));
    }

    if let Some(reason) = v.session.issue_for("GPU Mode") {
        body = body.push(caption(reason).color(AMBER));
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
    overdrive = overdrive
        .push(btn(
            "Off",
            od == Some(0.),
            ready.then_some(Message::Panel(false)),
        ))
        .push(btn(
            "On",
            od == Some(1.),
            ready.then_some(Message::Panel(true)),
        ));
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
    if let Some(reason) = v.session.issue_for("Panel Overdrive") {
        body = body.push(caption(format!("Panel Overdrive · {reason}")).color(AMBER));
    }
    for (key, label) in [
        ("asus.gpu_mode", "GPU mode"),
        ("asus.sag", "Smart Access Graphics"),
        ("asus.panel_od", "Panel Overdrive"),
    ] {
        if let Some(reason) = v.problem(key) {
            body = body.push(note(format!("{label} · {reason}")));
        }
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

pub(super) fn brightness_supported(value: u8, max: Option<f64>) -> bool {
    max.is_some_and(|n| n.is_finite() && n.fract() == 0. && f64::from(value) <= n)
}

impl Setting {
    fn confirmed(self, v: &View<'_>) -> Option<(u8, &'static str)> {
        let number = v.number(self.reading)?;
        self.options
            .iter()
            .copied()
            .find(|&(code, _)| number == f64::from(code))
    }
    fn selection(self, draft: &str) -> Option<(u8, &'static str)> {
        self.options
            .iter()
            .copied()
            .find(|&(_, name)| name == draft)
    }

    fn supported(self, value: u8, max: Option<f64>) -> bool {
        self.key != BRIGHTNESS.key || brightness_supported(value, max)
    }

    fn controls(self, v: &View<'_>, max: Option<f64>) -> Tile {
        let selected = self
            .selection(v.draft(self.key))
            .or_else(|| self.confirmed(v));
        let live = self
            .confirmed(v)
            .map_or_else(|| v.value(self.reading), |(_, s)| s.to_owned());
        let mut options = Row::new().spacing(4);
        for &(value, name) in self.options {
            let supported = self.supported(value, max);
            options = options.push(btn(
                name,
                supported && selected == Some((value, name)),
                (supported && !v.session.busy())
                    .then(|| Message::Edit(self.key.into(), name.into())),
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

// Live values may complete a temporary animation preview, never a profile edit.
// Validate the draft on every redraw in case the reported maximum changed.
fn requests(drafts: [&str; 3], max: Option<f64>) -> Vec<(String, String)> {
    LIGHTING
        .into_iter()
        .zip(drafts)
        .filter_map(|(setting, draft)| {
            let (code, name) = setting.selection(draft)?;
            setting
                .supported(code, max)
                .then(|| (setting.key.to_owned(), name.to_owned()))
        })
        .collect()
}

fn keyboard(v: &View<'_>, compact: bool) -> Tile {
    let mut controls = Column::new().spacing(12);
    let max = v.number("keyboard.max_brightness");
    let drafts = LIGHTING.map(|setting| v.draft(setting.key));
    let selected = requests(drafts, max);
    let blocked = !drafts[0].is_empty() && !selected.iter().any(|(k, _)| k == BRIGHTNESS.key);
    for setting in LIGHTING {
        controls = controls.push(setting.controls(v, max));
        if let Some(reason) = v.session.issue_for(setting.key) {
            controls = controls.push(caption(reason).color(AMBER));
        }
        if setting.key == BRIGHTNESS.key && (blocked || max.is_none()) {
            let why = if let Some(n) = max {
                format!(
                    "Draft brightness exceeds the current maximum of {n}. Choose another level."
                )
            } else {
                format!(
                    "Maximum brightness · {}. Brightness edits paused.",
                    v.value("keyboard.max_brightness")
                )
            };
            controls = controls.push(caption(why).color(AMBER));
            if let Some(reason) = v.problem("keyboard.max_brightness") {
                controls = controls.push(note(reason));
            }
        }
        // Effect and speed share a firmware packet. Report a shared failure once.
        if let Some(reason) = v.problem(setting.reading)
            && (setting.key != SPEED.key
                || v.problem(EFFECT.reading).as_deref() != Some(reason.as_str()))
        {
            controls = controls.push(note(reason));
        }
    }
    controls = controls.push(
        row![
            btn(
                if blocked && !selected.is_empty() {
                    "Save animation only"
                } else {
                    "Save to profile"
                },
                false,
                (!selected.is_empty()).then_some(Message::SaveKeyboard(selected))
            ),
            btn(
                "Clear draft",
                false,
                drafts
                    .iter()
                    .any(|s| !s.is_empty())
                    .then_some(Message::ClearGroup("Keyboard · "))
            )
        ]
        .spacing(6)
        .wrap(),
    );
    let controls = controls.extend(v.saved_controls("Keyboard · "));
    let simulated = v.session.simulated();
    let mut details = column![tag(if simulated {
        "Simulated request"
    } else {
        "Request preview"
    })]
    .spacing(8);
    if drafts.iter().all(|s| s.is_empty()) {
        details = details.push(note(if simulated {
            "Select a level or effect to apply it immediately in simulation."
        } else {
            "Choose a setting to preview its request."
        }));
    }
    if blocked {
        details = details.push(caption(format!("Brightness · {} skipped", drafts[0])).color(AMBER));
    } else if let Some((level, _)) = BRIGHTNESS.selection(drafts[0]) {
        details = details.push(caption(format!("brightness     {level}")).color(WHITE));
        if level == 0 {
            details = details.push(note("Backlight off. Effect and speed stay selected."));
        }
    }
    if !drafts[1].is_empty() || !drafts[2].is_empty() {
        let choice = |setting: Setting| {
            setting
                .selection(v.draft(setting.key))
                .or_else(|| setting.confirmed(v))
                .map(|x| x.0)
        };
        let effect = choice(EFFECT);
        let speed = choice(SPEED);
        details = details.push(caption(animation(effect, speed)).color(WHITE));
        if effect.is_some() && speed.is_some() {
            details = details.push(note("Animation request · Temporary until reboot"));
        }
        if effect == Some(0) {
            details = details.push(note("Effect off keeps the backlight steady."));
        }
    }
    let persistence = match v.number("keyboard.persistence") {
        Some(0.) => "Temporary".to_string(),
        Some(1.) => "Saved to firmware".to_string(),
        _ => v.value("keyboard.persistence"),
    };
    details = details
        .push(note(format!("Live firmware persistence · {persistence}")))
        .push(note(
            "Save stores only your edits in the local profile. It sends no request.",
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
    fn only_a_confirmed_idle_pair_can_start_a_preview() {
        use GpuMode::*;
        for target in GpuMode::ALL {
            assert!(preview_request(None, target, false).is_none());
            assert!(preview_request(Some(target), target, false).is_none());
            assert!(preview_request(Some(Ultimate), target, true).is_none());
        }
        assert_eq!(
            preview_request(Some(Ultimate), Integrated, false),
            Some(Message::PreviewGpu(Some((Ultimate, Integrated))))
        );
    }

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
    fn save_includes_only_explicit_edits_and_obeys_current_maximum() {
        assert!(requests(["", "", ""], Some(3.)).is_empty());
        let high = ["High", "", ""];
        assert_eq!(
            requests(high, Some(3.)),
            [(BRIGHTNESS.key.to_owned(), "High".to_owned())]
        );
        for maximum in [None, Some(2.), Some(f64::NAN)] {
            assert!(requests(high, maximum).is_empty());
            assert_eq!(
                requests(["High", "", "Fast"], maximum),
                [(SPEED.key.to_owned(), "Fast".to_owned())]
            );
        }
        assert!(requests(["Off", "", ""], None).is_empty());
        assert_eq!(requests(["Off", "Off", "Slow"], Some(2.)).len(), 3);
        assert_eq!(
            requests(["", "Strobing", ""], None),
            [(EFFECT.key.to_owned(), "Strobing".to_owned())]
        );
    }
    #[test]
    fn unknown_effect_or_speed_never_creates_a_packet() {
        assert!(!animation(None, Some(2)).contains("kbd_rgb_mode"));
        assert!(!animation(Some(1), None).contains("kbd_rgb_mode"));
        assert_eq!(animation(Some(10), Some(2)), "kbd_rgb_mode   0 10 0 0 0 2");
        assert_eq!(animation(Some(0), Some(0)), "kbd_rgb_mode   0 0 0 0 0 0");
    }
}
