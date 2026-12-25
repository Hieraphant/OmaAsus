//! Both dashboards render the same acquisition snapshot. Only the layout changes.
pub(crate) mod plot;
use crate::{
    Message, Session, Surface,
    telemetry::{CPU_FAN, Demand, GPU_FAN, Reading, Store, Value},
    ui::{AMBER, LINE, MINT, MUTED, PANEL, WHITE, action, box_style, caption},
};
use iced::{
    Border, Center, Color, Element, Fill, Font,
    Length::FillPortion,
    color,
    widget::{Column, Row, button, column, container, progress_bar, row, space, text, tooltip},
};
use plot::{Scale, chart};
use std::{sync::Arc, time::Instant};

type Tile = Element<'static, Message>;
const CPU: Color = color!(0x9ddfb2);
const IGPU: Color = color!(0xc8a7ff);
const RX: Color = color!(0x44e4d7);
const POWER: Color = color!(0xffbd7f);
const FAN: Color = color!(0xe59bbd);
const GRID: Color = color!(0x2a4139);
const LABEL: Color = color!(0x96cbb5);
const CARD: Color = color!(0x192a24);
const THERMAL: [(&str, &str, Color); 3] = [
    ("cpu.tctl", "CPU Tctl", CPU),
    ("igpu.edge", "680M edge", IGPU),
    ("rx.edge", "RX 7700S edge", RX),
];

fn tag(label: &str) -> Tile {
    text(label.to_uppercase())
        .size(11)
        .font(Font::MONOSPACE)
        .color(LABEL)
        .into()
}

fn panel(body: impl Into<Tile>, compact: bool) -> Tile {
    container(body)
        .width(Fill)
        .padding(if compact { [8, 12] } else { [13, 16] })
        .style(|_| box_style(CARD, LINE))
        .into()
}

fn separator(height: u32) -> Tile {
    container(space().width(1).height(height))
        .style(|_| container::background(GRID))
        .into()
}

// OS power mode is a one-shot command. There is deliberately no state to
// highlight for it. Keyboard selection comes from shared live readback.
const OS_MODES: [(&str, &str); 3] = [
    ("Power saver", "power-saver"),
    ("Balanced", "balanced"),
    ("Performance", "performance"),
];
const LEVELS: [&str; 4] = ["Off", "Low", "Med", "High"];

fn choices(
    labels: impl IntoIterator<Item = &'static str>,
    selected: Option<usize>,
    action: impl Fn(usize) -> Option<Message>,
) -> Tile {
    let mut row = Row::new().spacing(5);
    for (i, label) in labels.into_iter().enumerate() {
        let active = selected == Some(i);
        row = row.push(
            button(text(label.to_owned()).size(12).width(Fill).align_x(Center))
                .width(Fill)
                .padding([7, 1])
                .on_press_maybe(action(i))
                .style(move |_, status| button::Style {
                    background: Some(
                        if active {
                            color!(0x274c3d)
                        } else if status == button::Status::Hovered {
                            LINE
                        } else {
                            PANEL
                        }
                        .into(),
                    ),
                    border: Border {
                        color: if active { MINT } else { color!(0x364b42) },
                        width: 1.,
                        radius: 5.into(),
                    },
                    text_color: if active || status != button::Status::Disabled {
                        WHITE
                    } else {
                        MUTED
                    },
                    ..Default::default()
                }),
        );
    }
    row.into()
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Metric {
    Valid(f64),
    Sleeping,
    Stale,
    Unavailable,
}
impl Metric {
    fn from(reading: Option<Reading<'_>>, status: Option<Reading<'_>>) -> Self {
        if let Some(r) = status
            && !r.stale
            && matches!(&r.field.value,Ok(Value::Text(s)) if s=="suspended")
        {
            return Self::Sleeping;
        }
        match reading {
            Some(r) if r.stale => Self::Stale,
            Some(r) => r.field.numeric().map_or(Self::Unavailable, Self::Valid),
            None => Self::Unavailable,
        }
    }

    fn label(self, unit: &str, places: usize) -> String {
        match self {
            Self::Valid(0.) if unit == "rpm" => "Stopped · 0 rpm".into(),
            Self::Valid(n) => format!(
                "{n:.places$}{}{unit}",
                if unit == "%" || unit.is_empty() {
                    ""
                } else {
                    " "
                }
            ),
            Self::Sleeping => "Sleeping".into(),
            Self::Stale => "Stale".into(),
            Self::Unavailable => "Unavailable".into(),
        }
    }

    fn show(self, unit: &str, places: usize, size: u32, ink: Color) -> Tile {
        let (size, ink) = match self {
            Self::Valid(0.) if unit == "rpm" => (12, WHITE),
            Self::Valid(_) => (size, ink),
            Self::Stale => (12, AMBER),
            _ => (12, MUTED),
        };
        text(self.label(unit, places))
            .font(Font::MONOSPACE)
            .size(size)
            .color(ink)
            .into()
    }
    fn fraction(self, peak: Option<f64>) -> f32 {
        match (self, peak) {
            (Self::Valid(n), Some(peak)) if peak > 0. => (n / peak).clamp(0., 1.) as f32,
            _ => 0.,
        }
    }
}

fn os_actions(ready: bool) -> Tile {
    choices(OS_MODES.map(|(label, _)| label), None, |i| {
        ready.then_some(Message::SetOs(OS_MODES[i].1))
    })
}

fn brightness_actions(ready: bool, level: Metric, max: Metric) -> Tile {
    let supported = |i: usize| match max {
        Metric::Valid(m) => crate::asus::brightness_supported(i as u8, Some(m)),
        _ => false,
    };
    let selected = (0..LEVELS.len()).find(|&i| supported(i) && level == Metric::Valid(i as f64));
    choices(LEVELS, selected, |i| {
        (ready && supported(i)).then_some(Message::Brightness(LEVELS[i]))
    })
}

struct Dashboard<'a> {
    store: &'a Arc<Store>,
    now: Instant,
    demand: Demand,
    quick: bool,
    compact: bool,
}

impl Dashboard<'_> {
    fn reading(&self, key: &str) -> Option<Reading<'_>> {
        self.store.reading(key, self.now, self.demand)
    }

    fn metric(&self, key: &str) -> Metric {
        let status = match key.split_once('.').map(|x| x.0) {
            Some("rx") => self.reading("rx.status"),
            Some("igpu") => self.reading("igpu.status"),
            _ => None,
        };
        Metric::from(self.reading(key), status)
    }

    // Explain the actual source, including a fallback, without replacing
    // the surrounding live readings with diagnostic text.
    fn detail(&self, key: &str, content: Tile) -> Tile {
        let Some(r) = self.reading(key) else {
            return content;
        };
        let mut info = format!(
            "{}\n{} · {:.1} s ago",
            r.field.label,
            r.field.source,
            r.age.as_secs_f32()
        );
        if let Err(reason) = &r.field.value {
            info.push_str(&format!("\n{reason}"));
        }
        if (r.stale || r.field.value.is_err())
            && let Some(last) = r.last_good_age
        {
            info.push_str(&format!(
                "\nLast good sample · {:.1} s ago",
                last.as_secs_f32()
            ));
        }
        tooltip(
            content,
            container(text(info).size(12).color(WHITE)).max_width(285),
            tooltip::Position::Top,
        )
        .gap(6)
        .padding(8)
        .snap_within_viewport(true)
        .style(|_| box_style(PANEL, LINE))
        .into()
    }

    fn profile(&self, session: &Session) -> Tile {
        let active = &session.profiles;
        let helper = match self.reading("system.helper") {
            None => "Checking",
            Some(r) if r.stale => "Stale",
            Some(r) => match &r.field.value {
                Ok(Value::Text(s)) => s.as_str(),
                _ => "Unavailable",
            },
        };
        let helper_ink = if helper == "Running" { MINT } else { MUTED };
        column![
            row![tag("Active app profile"), space::horizontal(),]
                .extend((!self.quick).then(|| {
                    text(format!("Helper · {helper}"))
                        .size(12)
                        .color(helper_ink)
                        .into()
                }))
                .align_y(Center),
            iced::widget::Row::new()
                .spacing(4)
                .extend(
                    active
                        .list
                        .iter()
                        .enumerate()
                        .map(|(i, p)| crate::panel::btn(
                            &p.name,
                            i == active.active,
                            (!session.busy()).then(|| Message::SelectProfile(p.name.clone()))
                        ))
                )
                .wrap(),
            crate::panel::outcome(session),
        ]
        .spacing(if self.quick { 6 } else { 10 })
        .width(Fill)
        .into()
    }

    fn controls(&self, session: &Session) -> Tile {
        let ready = session.simulated() && !session.busy();
        let level = self.metric("keyboard.brightness");
        let max = self.metric("keyboard.max_brightness");
        let readback = match (level, max) {
            (Metric::Valid(v), Metric::Valid(m)) => format!("{v} / {m}"),
            (Metric::Valid(v), _) => format!("{v} · Max {}", max.label("", 0)),
            _ => level.label("", 0),
        };
        panel(
            column![
                row![
                    tag("OS power mode"),
                    space::horizontal(),
                    caption(if session.simulated() {
                        "Manual · Untracked"
                    } else {
                        "Read-only"
                    })
                ],
                os_actions(ready),
                row![
                    tag("Keyboard brightness"),
                    space::horizontal(),
                    caption(readback)
                ],
                brightness_actions(ready, level, max),
            ]
            .spacing(6),
            true,
        )
    }

    fn thermal(&self) -> Tile {
        let mut legends = Row::new().spacing(6);
        for (key, label, ink) in THERMAL {
            let dot = container(space().width(6).height(6)).style(move |_| container::Style {
                background: Some(ink.into()),
                border: Border::default().rounded(3),
                ..Default::default()
            });
            legends = legends.push(
                column![
                    row![
                        dot,
                        text(label.to_owned())
                            .size(if self.quick { 11 } else { 12 })
                            .color(ink)
                    ]
                    .spacing(5)
                    .align_y(Center),
                    self.detail(
                        key,
                        self.metric(key)
                            .show("°C", 1, if self.quick { 15 } else { 18 }, WHITE)
                    ),
                ]
                .width(Fill)
                .spacing(2),
            );
        }
        column![
            legends,
            chart(
                self.store,
                &THERMAL.map(|(key, _, ink)| (key, ink)),
                Scale::Temperature,
                if self.quick { 43. } else { 55. }
            )
        ]
        .width(Fill)
        .spacing(5)
        .into()
    }

    fn top(&self, session: &Session) -> Tile {
        if self.quick {
            return column![
                panel(self.profile(session), true),
                self.controls(session),
                panel(self.thermal(), true)
            ]
            .spacing(7)
            .into();
        }
        let top = row![
            container(self.profile(session)).width(FillPortion(4)),
            separator(88),
            container(self.thermal()).width(FillPortion(6)),
        ]
        .spacing(if self.compact { 12 } else { 22 })
        .align_y(Center);
        container(top)
            .width(Fill)
            .padding([13, 16])
            .style(|_| box_style(PANEL, LINE))
            .into()
    }

    fn pairs(&self) -> Tile {
        let mut groups = Row::new()
            .spacing(if self.quick { 7 } else { 16 })
            .align_y(Center);
        for (i, fields) in [
            [
                ("CPU core", "apu.core.value"),
                ("Native package", "cpu.package"),
            ],
            [
                ("APU skin", "apu.skin_apu.value"),
                ("APU PPT", "apu.apu.value"),
            ],
            [
                ("dGPU skin", "apu.skin_dgpu.value"),
                ("RX 7700S draw", "rx.power"),
            ],
        ]
        .into_iter()
        .enumerate()
        {
            if i != 0 {
                groups = groups.push(separator(if self.quick { 68 } else { 45 }));
            }
            let mut pair = Column::new().width(Fill).spacing(6);
            for (index, (name, key)) in fields.into_iter().enumerate() {
                let (units, ink) = if index == 0 {
                    ("°C", WHITE)
                } else {
                    ("W", POWER)
                };
                let label = text(name)
                    .size(if self.quick { 11 } else { 13 })
                    .color(MUTED);
                let value = self.metric(key).show(
                    units,
                    if key == "apu.apu.value" { 3 } else { 1 },
                    if self.compact { 14 } else { 16 },
                    ink,
                );
                let value = self.detail(key, value);
                if self.quick {
                    pair = pair.push(column![label, value].spacing(1))
                } else {
                    pair = pair.push(row![label, space::horizontal(), value].align_y(Center))
                }
            }
            groups = groups.push(pair);
        }
        let (age, ink) = match self.store.apu_age(self.now, self.demand) {
            Some((age, stale)) => (
                format!(
                    "RyzenAdj · {}{} s ago",
                    if stale { "Stale · " } else { "" },
                    age.as_secs()
                ),
                if stale { AMBER } else { MUTED },
            ),
            None => ("RyzenAdj unavailable".to_owned(), MUTED),
        };
        let stamp = text(age).color(ink).size(12);
        let limit = row![
            text("Sustained limit").size(12).color(MUTED),
            self.detail(
                "apu.stapm.limit",
                self.metric("apu.stapm.limit").show("W", 1, 13, WHITE)
            )
        ]
        .spacing(7)
        .align_y(Center);
        let info: Tile = if self.quick {
            row![stamp, container(limit).align_right(Fill)]
                .spacing(8)
                .align_y(Center)
                .into()
        } else {
            row![stamp, space::horizontal(), limit]
                .align_y(Center)
                .into()
        };
        panel(
            column![
                groups,
                container(space().width(Fill).height(1)).style(|_| container::background(GRID)),
                info
            ]
            .spacing(8),
            self.compact,
        )
    }

    fn trends(&self) -> Tile {
        let mut cards = Vec::<Tile>::new();
        for (title, key, clock, ink, scale) in [
            (
                "CPU load",
                "cpu.load",
                Some("cpu.fastest"),
                CPU,
                Scale::Load,
            ),
            ("RX 7700S load", "rx.busy", Some("rx.sclk"), RX, Scale::Load),
            (
                "Package · PPT fast",
                "apu.fast.value",
                None,
                POWER,
                Scale::Power,
            ),
        ] {
            let metric = self.metric(key);
            let value = if clock.is_some() {
                metric.show("%", 0, if self.quick { 18 } else { 23 }, ink)
            } else {
                metric.show("W", 1, if self.quick { 18 } else { 23 }, ink)
            };
            let detail: Tile = match clock {
                Some(clock) => {
                    let rate = self.metric(clock);
                    if metric == rate && !matches!(metric, Metric::Valid(_)) {
                        space().into()
                    } else {
                        self.detail(clock, caption(rate.label("MHz", 0)).into())
                    }
                }
                None => caption("RyzenAdj").into(),
            };
            let graph = chart(
                self.store,
                &[(key, ink)],
                scale,
                if self.quick { 40. } else { 50. },
            );
            let title = tag(title);
            let line = row![self.detail(key, value), space::horizontal(), detail]
                .height(if self.quick { 23 } else { 29 })
                .align_y(Center);
            cards.push(if self.quick {
                panel(
                    row![column![title, line].width(173).spacing(3), graph]
                        .align_y(Center)
                        .spacing(9),
                    true,
                )
            } else {
                panel(column![title, line, graph].spacing(5), self.compact)
            });
        }
        if self.quick {
            Column::with_children(cards).spacing(7).into()
        } else {
            Row::with_children(cards).spacing(10).into()
        }
    }

    fn fans(&self) -> Tile {
        let mut body = column![tag("Fan speeds")].spacing(if self.quick { 9 } else { 13 });
        let mut peaks = Vec::new();
        for (key, name) in [(CPU_FAN, "CPU"), (GPU_FAN, "GPU")] {
            let rpm = self.metric(key);
            let peak = self.store.peak(key);
            let meter = progress_bar(0.0..=1.0, rpm.fraction(peak))
                .girth(7)
                .style(|_| progress_bar::Style {
                    background: color!(0x344b42).into(),
                    bar: FAN.into(),
                    border: Border::default().rounded(4),
                });
            let label = text(format!("{name} fan")).size(13).color(WHITE).width(58);
            let value = container(self.detail(key, rpm.show("rpm", 0, 13, WHITE))).align_right(114);
            body = body.push(row![label, meter, value].align_y(Center).spacing(6));
            peaks.push(format!(
                "{name} {}",
                peak.map_or_else(|| "—".to_owned(), |n| format!("{n:.0}"))
            ));
        }
        if !self.quick {
            body = body.push(
                text(format!("Observed peaks · {} rpm", peaks.join("  /  ")))
                    .size(12)
                    .color(MUTED),
            );
        }
        panel(body, self.compact)
    }

    fn other(&self) -> Tile {
        let mut rows = column![tag("Other temperatures")].spacing(5);
        let mut found = false;
        for key in self.store.keys().filter(|k| k.starts_with("aux.")) {
            let Some(r) = self.reading(key) else { continue };
            let label = text(r.field.label.clone())
                .width(Fill)
                .size(12)
                .color(MUTED);
            let value = self.detail(key, self.metric(key).show("°C", 1, 12, WHITE));
            rows = rows.push(row![label, value].spacing(8).align_y(Center));
            found = true;
        }
        if !found {
            rows = rows.push(caption("No additional sensors available"));
        }
        panel(rows, self.compact)
    }
}

pub(super) fn content(
    store: &Arc<Store>,
    session: &Session,
    surface: Surface,
    now: Instant,
    demand: Demand,
    wide: bool,
) -> Tile {
    let quick = surface == Surface::Quick;
    let dash = Dashboard {
        store,
        now,
        demand,
        quick,
        compact: quick || !wide,
    };
    let header = row![
        text("Dashboard")
            .size(if quick { 17 } else { 20 })
            .color(WHITE),
        space::horizontal(),
        caption(format!(
            "{} · {} Hz",
            session.telemetry.mode().label(),
            session.hz
        )),
        button(text("Sources").size(12))
            .style(action(false))
            .padding([5, 9])
            .on_press(Message::Sources(surface))
    ]
    .align_y(Center)
    .spacing(8);
    let bottom: Tile = if quick {
        column![dash.fans(), dash.other()].spacing(7).into()
    } else {
        row![
            container(dash.fans()).width(FillPortion(3)),
            container(dash.other()).width(FillPortion(2))
        ]
        .spacing(10)
        .into()
    };
    column![
        header,
        dash.top(session),
        dash.pairs(),
        dash.trends(),
        bottom
    ]
    .spacing(if quick { 7 } else { 10 })
    .width(Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telemetry::Field;
    use std::time::Duration;

    fn read(field: &Field, stale: bool) -> Reading<'_> {
        Reading {
            field,
            stale,
            sleeping: false,
            age: Duration::ZERO,
            last_good_age: None,
        }
    }

    #[test]
    fn quick_dispatches_one_manual_command_and_respects_unavailable_maxima() {
        use iced::{
            Event, Renderer, Size,
            advanced::{Layout, Shell, clipboard, layout, mouse, widget::Tree},
        };
        let renderer = Renderer::new(Font::DEFAULT, iced::Pixels(16.));
        let click = |mut tile: Tile, index: usize| {
            let mut tree = Tree::empty();
            tree.diff(tile.as_widget());
            let widget = tile.as_widget_mut();
            let limits = layout::Limits::new(Size::ZERO, Size::new(340., 120.));
            let node = widget.layout(&mut tree, &renderer, &limits);
            let cursor = mouse::Cursor::Available(node.children()[index].bounds().center());
            let mut messages = vec![];
            for event in [
                mouse::Event::ButtonPressed(mouse::Button::Left),
                mouse::Event::ButtonReleased(mouse::Button::Left),
            ] {
                widget.update(
                    &mut tree,
                    &Event::Mouse(event),
                    Layout::new(&node),
                    cursor,
                    &renderer,
                    &mut clipboard::Null,
                    &mut Shell::new(&mut messages),
                    &node.bounds(),
                );
            }
            messages
        };
        for (i, mode) in ["power-saver", "balanced", "performance"]
            .into_iter()
            .enumerate()
        {
            assert_eq!(click(os_actions(true), i), [Message::SetOs(mode)]);
            assert!(click(os_actions(false), i).is_empty());
        }
        let low = Metric::Valid(1.);
        let max = Metric::Valid(2.);
        assert_eq!(
            click(brightness_actions(true, low, max), 2),
            [Message::Brightness("Med")]
        );
        assert!(click(brightness_actions(true, low, max), 3).is_empty());
        assert!(click(brightness_actions(false, low, max), 1).is_empty());
        for bad in [Metric::Stale, Metric::Unavailable, Metric::Valid(2.5)] {
            assert!(click(brightness_actions(true, low, bad), 0).is_empty());
        }
    }

    #[test]
    fn sleep_is_local_to_the_adapter_and_never_inferred_from_sag_or_a_failed_sensor() {
        let status = Field {
            label: "Runtime".into(),
            unit: String::new(),
            source: String::new(),
            value: Ok(Value::Text("suspended".into())),
        };
        let missing = Field {
            value: Err("unreadable".into()),
            ..status.clone()
        };
        assert_eq!(
            Metric::from(Some(read(&missing, true)), Some(read(&status, false))),
            Metric::Sleeping
        );
        assert_eq!(
            Metric::from(Some(read(&missing, true)), Some(read(&status, true))),
            Metric::Stale
        );
        assert_eq!(
            Metric::from(Some(read(&missing, false)), None),
            Metric::Unavailable
        );
        let zero = Field {
            value: Ok(Value::Number(0.)),
            ..status
        };
        assert_eq!(
            Metric::from(Some(read(&zero, false)), None),
            Metric::Valid(0.)
        );
        assert_eq!(Metric::from(Some(read(&zero, true)), None), Metric::Stale);
    }

    #[test]
    fn gauges_use_each_fans_own_peak_and_preserve_zero() {
        assert_eq!(Metric::Valid(0.).label("rpm", 0), "Stopped · 0 rpm");
        assert_eq!(Metric::Valid(0.).label("W", 1), "0.0 W");
        assert_eq!(Metric::Valid(0.).fraction(Some(0.)), 0.);
        assert_eq!(Metric::Valid(2400.).fraction(Some(4800.)), 0.5);
        assert_eq!(Metric::Valid(2400.).fraction(Some(6000.)), 0.4);
        assert_eq!(Metric::Stale.fraction(Some(6000.)), 0.);
    }
}
