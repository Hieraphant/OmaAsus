//! Local fan profiles. The active ASUS table is read independently of the profile.
//! The session dispatches one simulated update after a nonempty save.
mod editor;

use crate::{
    panel::*,
    telemetry::{CPU_FAN, GPU_FAN},
};
use iced::{
    Border, Center, Fill, color,
    widget::{Column, Row, button, column, container, progress_bar, row, space, text},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Curve([(u8, u8); 8]);

// The eight rounded pairs from the checklist's interpolated anchor curves.
const PRESETS: [(&str, Curve); 3] = [
    (
        "Silent",
        Curve([
            (30, 20),
            (38, 24),
            (46, 28),
            (54, 34),
            (61, 41),
            (69, 56),
            (77, 76),
            (85, 100),
        ]),
    ),
    (
        "Balanced",
        Curve([
            (30, 30),
            (37, 34),
            (44, 37),
            (51, 42),
            (59, 53),
            (66, 66),
            (73, 82),
            (80, 100),
        ]),
    ),
    (
        "Performance",
        Curve([
            (30, 40),
            (36, 46),
            (43, 53),
            (49, 61),
            (56, 71),
            (62, 81),
            (69, 90),
            (75, 100),
        ]),
    ),
];

impl Curve {
    fn valid(self) -> bool {
        self.0.iter().all(|&(x, y)| x <= 100 && y <= 100)
            && self
                .0
                .windows(2)
                .all(|p| p[0].0 < p[1].0 && p[0].1 <= p[1].1)
    }

    // Always derive from the points at pointer-down. Backtracking unpushes
    // neighbors. Leave room for a 1°C step per remaining point on each side.
    fn moved(mut self, i: usize, temp: i16, duty: i16) -> Self {
        let p = &mut self.0;
        p[i] = (
            temp.clamp(i as i16, 93 + i as i16) as u8,
            duty.clamp(0, 100) as u8,
        );
        for j in i + 1..8 {
            p[j].0 = p[j].0.max(p[j - 1].0 + 1);
            p[j].1 = p[j].1.max(p[j - 1].1);
        }
        for j in (0..i).rev() {
            p[j].0 = p[j].0.min(p[j + 1].0 - 1);
            p[j].1 = p[j].1.min(p[j + 1].1);
        }
        self
    }

    fn saved(self) -> String {
        format!(
            "Custom · {}",
            self.0.map(|(t, d)| format!("{t}°C {d}%")).join(", ")
        )
    }

    fn parse(value: &str) -> Option<Self> {
        let mut pairs = value.strip_prefix("Custom · ")?.split(", ");
        let mut points = Self([(0, 0); 8]);
        for point in &mut points.0 {
            let (t, d) = pairs.next()?.strip_suffix('%')?.split_once("°C ")?;
            *point = (t.parse().ok()?, d.parse().ok()?);
        }
        (pairs.next().is_none() && points.valid()).then_some(points)
    }

    fn firmware(v: &View<'_>, fan: Fan) -> Option<Self> {
        let mut points = Self([(0, 0); 8]);
        for (i, point) in points.0.iter_mut().enumerate() {
            let key = format!("fan.{}.point{}", fan.device, i + 1);
            *point = (
                v.number(&format!("{key}.temp"))?.round() as u8,
                v.number(&format!("{key}.duty"))?.round() as u8,
            );
        }
        points.valid().then_some(points)
    }

    fn packet(self) -> String {
        self.0
            .map(|(t, d)| format!("{t}° / {}", pwm(d)))
            .join("   ·   ")
    }
}

// Preserve an invalid record for inspection and explicit removal. Neither
// the active firmware curve nor Auto is a substitute for a broken profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SavedFan {
    Unset,
    Invalid,
    Auto,
    Custom(Curve),
}

impl SavedFan {
    fn parse(raw: &str) -> Self {
        match raw {
            "" => Self::Unset,
            "Auto" => Self::Auto,
            _ => Curve::parse(raw).map_or(Self::Invalid, Self::Custom),
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Unset => "Unset",
            Self::Invalid => "Invalid",
            Self::Auto => "Auto",
            Self::Custom(_) => "Custom",
        }
    }
    fn preview(self) -> Option<(u8, Option<Curve>)> {
        match self {
            Self::Unset | Self::Invalid => None,
            Self::Auto => Some((2, None)),
            Self::Custom(curve) => Some((1, Some(curve))),
        }
    }
}

fn pwm(duty: u8) -> u8 {
    ((u16::from(duty) * 255 + 50) / 100) as u8
}

#[derive(Clone, Copy)]
struct Fan {
    label: &'static str,
    key: &'static str,
    device: &'static str,
    rpm: &'static str,
}

const FANS: [Fan; 2] = [
    Fan {
        label: "CPU fan",
        key: "Cooling · CPU fan",
        device: "cpu",
        rpm: CPU_FAN,
    },
    Fan {
        label: "GPU fan",
        key: "Cooling · GPU fan",
        device: "gpu",
        rpm: GPU_FAN,
    },
];

impl Fan {
    fn save(self, value: impl Into<String>) -> Message {
        Message::SaveOne(self.key.into(), value.into())
    }

    fn gauge(self, v: &View<'_>) -> Tile {
        let rpm = v.number(self.rpm);
        let stale = v.reading(self.rpm).is_some_and(|r| r.stale);
        let peak = v.store.peak(self.rpm);
        let (status, fill) = speed(rpm, stale, peak);
        let meter = progress_bar(0.0..=1.0, fill)
            .girth(7)
            .style(|_| progress_bar::Style {
                bar: color!(0xe59bbd).into(),
                background: LINE.into(),
                border: Border::default().rounded(4),
            });
        let mut gauge = column![
            row![
                text(self.label).size(13).color(WHITE),
                space::horizontal(),
                caption(status).color(if stale || rpm.is_none() { AMBER } else { WHITE })
            ]
            .spacing(4)
            .align_y(Center),
            meter
        ]
        .spacing(6);
        if let Some(reason) = v.problem(self.rpm) {
            gauge = gauge.push(note(reason));
        }
        gauge.into()
    }
}

fn speed(rpm: Option<f64>, stale: bool, peak: Option<f64>) -> (String, f32) {
    if stale {
        return ("Stale".into(), 0.0);
    }
    match rpm {
        None => ("Offline".into(), 0.0),
        Some(0.) => ("Stopped · 0 rpm".into(), 0.0),
        Some(n) => (
            format!("{n:.0} rpm"),
            peak.filter(|p| *p > 0.)
                .map_or(0., |p| (n / p).clamp(0., 1.) as f32),
        ),
    }
}

fn side(v: &View<'_>, selected: usize) -> Tile {
    let mut targets = Row::new().spacing(6);
    for (i, fan) in FANS.into_iter().enumerate() {
        let label = SavedFan::parse(v.saved(fan.key)).label();
        targets = targets.push(
            button(column![text(fan.label).size(14), text(label).size(12)].spacing(2))
                .width(Fill)
                .padding([7, 10])
                .style(action(selected == i))
                .on_press_maybe((selected != i).then_some(Message::Fold(v.surface, "GPU fan"))),
        );
    }
    let peak = |fan: Fan| {
        v.store
            .peak(fan.rpm)
            .map_or_else(|| "—".to_string(), |n| format!("{n:.0}"))
    };
    let peaks = note(format!(
        "Peak RPM   ·   CPU {}   /   GPU {}",
        peak(FANS[0]),
        peak(FANS[1])
    ));
    if v.quick || v.width < 780. {
        let meters: Tile = if v.width >= 385. {
            row![FANS[0].gauge(v), FANS[1].gauge(v)].spacing(13).into()
        } else {
            column![FANS[0].gauge(v), FANS[1].gauge(v)]
                .spacing(6)
                .into()
        };
        return card(
            column![
                targets,
                meters,
                peaks,
                note(format!(
                    "ASUS · {}   /   CPU {}   /   GPU {}",
                    v.value("fan.table"),
                    v.value("fan.cpu.mode"),
                    v.value("fan.gpu.mode")
                ))
            ]
            .spacing(8),
        );
    }
    let outputs = card(column![tag(format!("Outputs · {}", v.profile())), targets].spacing(9));
    let speeds = card(
        column![
            tag("Live readings"),
            FANS[0].gauge(v),
            FANS[1].gauge(v),
            peaks
        ]
        .spacing(11),
    );
    let mut controls = Column::new().spacing(7);
    for fan in FANS {
        controls = controls.push(split(
            fan.label,
            v.value(&format!("fan.{}.mode", fan.device)),
        ));
    }
    let hardware = card(
        column![
            tag("ASUS firmware"),
            split("Active table", v.value("fan.table")),
            controls
        ]
        .spacing(7),
    );
    column![outputs, speeds, hardware].spacing(10).into()
}

fn editor_panel(v: &View<'_>, selected: usize) -> Tile {
    let fan = FANS[selected];
    let busy = v.session.busy();
    let local = v.saved(fan.key);
    let prior = v.previous(fan.key);
    let record = SavedFan::parse(local);
    let saved = match record {
        SavedFan::Custom(points) => Some(points),
        _ => None,
    };
    let auto = record == SavedFan::Auto;
    let firmware = Curve::firmware(v, fan);
    let curve = saved
        .or_else(|| if auto { Curve::parse(prior) } else { None })
        .or(firmware);

    let mut controls = row![
        heading(fan.label),
        space::horizontal(),
        btn("Auto", auto, (!busy).then(|| fan.save("Auto"))),
        btn(
            "Custom",
            saved.is_some(),
            curve.filter(|_| !busy).map(|p| fan.save(p.saved()))
        )
    ]
    .align_y(Center)
    .spacing(5);
    if !local.is_empty() {
        controls = controls.push(btn("Clear", false, (!busy).then(|| fan.save(""))));
    }
    let mut body = column![controls].spacing(12);
    if let Some(reason) = v.session.issue_for(fan.key) {
        body = body.push(caption(reason).color(AMBER));
    }
    if record == SavedFan::Invalid {
        body = body.push(
            caption(
                "Invalid saved curve. Clear it or choose a replacement. PWM preview unavailable.",
            )
            .color(AMBER),
        );
    }
    if auto {
        body = body.push(note(
            "Auto uses firmware control. Choose Custom or a preset to edit points.",
        ));
    } else if let Some(points) = curve {
        body = body.push(note(if saved.is_none() {
            "Active firmware curve · Edit a point to save a custom curve."
        } else {
            "Profile curve · Edits save on release."
        }));
        body = body.push(editor::plot(
            fan,
            v.profile(),
            points,
            v.quick || v.width < 780.,
            busy,
        ));
        body = body.push(note(
            "Drag to push neighboring points. Select a pair to adjust it with arrow keys.",
        ));
    } else {
        body = body.push(note(
            "No complete, ordered curve is available. Choose a preset to start editing.",
        ));
    }

    let mut presets = Row::new().spacing(4).align_y(Center);
    for (name, points) in PRESETS {
        presets = presets.push(btn(
            name,
            saved == Some(points),
            (!busy).then(|| fan.save(points.saved())),
        ));
    }
    let undo = (!busy && prior != local && v.has_previous(fan.key)).then(|| fan.save(prior));
    let mut commands = Row::new().spacing(5).align_y(Center);
    if !v.quick && v.width >= 860. {
        commands = commands.push(tag("Presets"));
    }
    body = body.push(
        commands
            .push(presets)
            .push(space::horizontal())
            .push(btn("Undo", false, undo)),
    );

    if let Some((mode, curve)) = record.preview() {
        let key = "Fan PWM preview";
        let open = v.expanded(key);
        let mut packet = column![
            row![
                btn(
                    if open { "Hide preview" } else { "Preview PWM" },
                    false,
                    Some(Message::Fold(v.surface, key))
                ),
                caption(format!("pwm{}_enable = {mode}", selected + 1))
            ]
            .spacing(9)
            .align_y(Center)
        ]
        .spacing(7);
        if open {
            packet = packet.push(if let Some(curve) = curve {
                column![
                    tag("Temperature (°C) / PWM (0–255)"),
                    caption(curve.packet()).color(WHITE)
                ]
                .spacing(5)
            } else {
                column![note("Auto sets mode 2 without changing any points.")]
            });
        }
        body = body.push(packet);
    }
    card(body.push(note(if v.session.simulated() {
        "Edits save to the active profile and apply in simulation. Clear removes the saved setting only."
    } else {
        "Saved curves belong to the active profile. Firmware writes are disabled."
    })))
}

pub fn view(v: &View<'_>) -> Tile {
    let selected = usize::from(v.expanded("GPU fan"));
    let controls = side(v, selected);
    let editor = editor_panel(v, selected);
    if v.quick || v.width < 780. {
        column![controls, editor].spacing(7).into()
    } else {
        column![
            row![
                container(controls).width(255),
                container(editor).width(Fill)
            ]
            .spacing(10)
        ]
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extremes_push_all_neighbors_in_both_directions() {
        let start = PRESETS[1].1;
        let high = start.moved(0, 120, 120);
        assert_eq!(high.0, std::array::from_fn(|i| (93 + i as u8, 100)));
        let low = high.moved(7, -1, -1);
        assert_eq!(low.0, std::array::from_fn(|i| (i as u8, 0)));
        for i in 0..8 {
            for t in -1..=101 {
                let pushed = start.moved(i, t, 100 - t);
                assert!(pushed.valid());
                assert_eq!(Curve::parse(&pushed.saved()), Some(pushed));
            }
        }
    }
    #[test]
    fn no_hidden_floor_or_fabricated_mode() {
        for duty in 0..=100 {
            assert_eq!(pwm(duty), (f64::from(duty) * 255. / 100.).round() as u8);
        }
        for s in ["", "Auto", "Custom · 12°C 18%"] {
            assert_eq!(Curve::parse(s), None);
        }
        let mut invalid = PRESETS[2].1;
        invalid.0[1] = invalid.0[0];
        assert_eq!(Curve::parse(&invalid.saved()), None);
    }
    #[test]
    fn saved_state_and_pwm_preview_always_agree() {
        let good = PRESETS[0].1;
        let mut reversed = good;
        reversed.0.swap(2, 3);
        for raw in [
            "Custom · corrupt",
            "auto",
            "Custom · 12°C 18%",
            &reversed.saved(),
        ] {
            let saved = SavedFan::parse(raw);
            assert_eq!(saved.label(), "Invalid");
            assert_eq!(saved.preview(), None);
        }
        assert_eq!(SavedFan::parse("").preview(), None);
        assert_eq!(SavedFan::parse("Auto").preview(), Some((2, None)));
        assert_eq!(
            SavedFan::parse(&good.saved()).preview(),
            Some((1, Some(good)))
        );
    }
    #[test]
    fn rpm_is_scaled_per_fan_and_failures_cannot_be_mistaken_for_zero() {
        assert_eq!(speed(Some(3000.), false, Some(6000.)).1, 0.5);
        assert_eq!(speed(Some(3000.), false, Some(4000.)).1, 0.75);
        assert_eq!(speed(Some(0.), false, None).0, "Stopped · 0 rpm");
        assert_eq!(speed(Some(0.), true, None).0, "Stale");
        assert_eq!(speed(None, false, None).0, "Offline");
    }
}
