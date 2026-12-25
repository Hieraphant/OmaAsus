//! Read-only presentation of one immutable store, shared by main and Quick.
use crate::ui::{AMBER, LINE, MINT, MUTED, PANEL, WHITE, action, box_style, caption};
use crate::{
    Message, Page, Session, Surface,
    telemetry::{CPU_FAN, Demand, GPU_FAN, GpuMode, Reading, Store, Value},
};
use iced::{
    Center, Color, Element, Fill, Font,
    widget::{Column, Row, button, column, container, row, space, text},
};
use std::time::Instant;

fn number(n: f64) -> String {
    let s = format!("{n:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn device_label(key: &str, value: f64) -> Option<&'static str> {
    Some(match (key, value) {
        ("asus.panel_od", 0.) | ("keyboard.effect", 0.) => "Off",
        ("asus.panel_od", 1.) => "On",
        ("keyboard.effect", 1.) => "Breathing",
        ("keyboard.effect", 10.) => "Strobing",
        ("keyboard.speed", 0.) => "Slow",
        ("keyboard.speed", 1.) => "Medium",
        ("keyboard.speed", 2.) => "Fast",
        ("keyboard.persistence", 0.) => "Temporary",
        ("keyboard.persistence", 1.) => "Saved to firmware",
        _ => return None,
    })
}

pub(crate) fn display(key: &str, reading: &Reading<'_>) -> (String, Color) {
    let field = reading.field;
    if reading.stale && field.value.is_ok() {
        return ("Stale".into(), AMBER);
    }
    match &field.value {
        Ok(Value::Number(n)) if *n == 0.0 && matches!(key, CPU_FAN | GPU_FAN) => {
            ("Stopped · 0 rpm".into(), WHITE)
        }
        Ok(Value::Number(n)) => {
            let label = if let Some(name) = device_label(key, *n) {
                name.to_owned()
            } else if field.unit.is_empty() {
                number(*n)
            } else {
                format!("{} {}", number(*n), field.unit)
            };
            (label, MINT)
        }
        Ok(Value::Text(s)) => (s.clone(), WHITE),
        Err(_) if matches!(key, "asus.gpu_mode" | "asus.sag" | "asus.panel_od") => {
            ("Unknown".into(), AMBER)
        }
        Err(_)
            if reading.stale && (matches!(key, CPU_FAN | GPU_FAN) || key.starts_with("apu.")) =>
        {
            ("Unavailable · stale".into(), AMBER)
        }
        Err(_) => ("Unavailable".into(), MUTED),
    }
}

struct View<'a> {
    store: &'a Store,
    now: Instant,
    demand: Demand,
    quick: bool,
    sources: bool,
}

impl View<'_> {
    fn gpu_mode(&self) -> Element<'static, Message> {
        let reading = self.store.reading("asus.gpu_mode", self.now, self.demand);
        let current = self.store.gpu_mode(self.now, self.demand);
        let mut tiles = Row::new().spacing(5);
        for mode in GpuMode::ALL {
            let active = current == Some(mode);
            let devices = match mode {
                GpuMode::Integrated => "Radeon 680M",
                GpuMode::Hybrid => "Radeon 680M\nRX 7700S",
                GpuMode::Ultimate => "RX 7700S",
            };
            let tile = column![
                text(mode.label())
                    .color(if active { MINT } else { WHITE })
                    .size(13),
                text(devices).color(MUTED).size(11),
            ]
            .spacing(5);
            tiles = tiles.push(
                container(tile)
                    .padding([9, 6])
                    .height(74)
                    .width(Fill)
                    .style(move |_| {
                        box_style(
                            if active { LINE } else { PANEL },
                            if active { MINT } else { LINE },
                        )
                    }),
            );
        }
        let refresh = button(text("Refresh").size(12))
            .style(action(false))
            .padding([6, 10])
            .on_press(Message::RefreshAsus);
        let mut result = column![
            row![
                text("GPU Mode").size(14).color(WHITE),
                space::horizontal(),
                refresh
            ]
            .align_y(Center),
            tiles,
        ]
        .spacing(8);
        match current {
            Some(mode) => {
                let note = match mode {
                    GpuMode::Integrated => "To enter Ultimate, confirm Hybrid first, then restart.",
                    GpuMode::Hybrid => {
                        "Ultimate requires a restart. Integrated takes effect without one."
                    }
                    GpuMode::Ultimate => {
                        "Restart into Hybrid and verify it before switching to Integrated."
                    }
                };
                result = result.push(text(note).size(12).color(MUTED));
                if self.sources {
                    let (disable, mux) = mode.pair();
                    result = result.push(caption(format!(
                        "dgpu_disable = {disable} · gpu_mux_mode = {mux}"
                    )));
                }
            }
            None => {
                let label = if reading.as_ref().is_some_and(|r| r.stale) {
                    "Unknown · stale"
                } else {
                    "Unknown"
                };
                result = result.push(text(label).size(13).color(AMBER));
                if let Some(Err(reason)) = reading.as_ref().map(|r| &r.field.value) {
                    result = result.push(caption(reason.clone()));
                }
            }
        }
        if let Some(reading) = reading {
            if self.sources {
                result = result.push(caption(format!(
                    "{} · {:.1} s ago",
                    reading.field.source,
                    reading.age.as_secs_f32()
                )));
            }
        }
        result.into()
    }

    fn field(&self, key: &str) -> Element<'static, Message> {
        let Some(reading) = self.store.reading(key, self.now, self.demand) else {
            return space().into();
        };
        let field = reading.field;
        let (value, ink) = display(key, &reading);
        let label = field
            .label
            .strip_prefix("Radeon 680M · ")
            .or_else(|| field.label.strip_prefix("RX 7700S · "))
            .filter(|_| {
                !matches!(
                    key,
                    "rx.sclk"
                        | "rx.busy"
                        | "rx.power"
                        | "rx.edge"
                        | "igpu.edge"
                        | "igpu.mode"
                        | "rx.mode"
                        | "igpu.status"
                        | "rx.status"
                )
            })
            .unwrap_or(&field.label);
        let mut content = Column::new().spacing(4).width(Fill);
        let label_text = text(label.to_string()).color(MUTED).size(13);
        let multiline = value.contains('\n')
            || value.chars().count() > 38
            || label.len() + value.len() > if self.quick { 40 } else { 62 };
        let value_text = text(value)
            .size(if multiline { 12 } else { 14 })
            .font(Font::MONOSPACE)
            .color(ink);
        if multiline {
            content = content.push(label_text).push(value_text);
        } else {
            content = content.push(
                row![label_text, space::horizontal(), value_text]
                    .spacing(5)
                    .align_y(Center),
            );
        }

        if matches!(key, CPU_FAN | GPU_FAN) {
            if let Some(peak) = self.store.peak(key) {
                if let Some(current) = field.numeric().filter(|_| !reading.stale) {
                    let fraction = if peak > 0.0 {
                        (current / peak * 1000.0).round() as u16
                    } else {
                        0
                    };
                    let mut meter = Row::new().width(Fill);
                    for (weight, color) in [(fraction, MINT), (1000 - fraction, LINE)] {
                        if weight > 0 {
                            meter = meter.push(
                                container(space().height(4))
                                    .width(iced::Length::FillPortion(weight))
                                    .style(move |_| container::background(color)),
                            );
                        }
                    }
                    content = content.push(meter);
                }
                content = content.push(caption(format!("Observed peak  {} rpm", number(peak))));
            }
        } else if let Some(points) = self.store.trace(key).filter(|p| p.len() > 1) {
            // A missing measurement occupies its own empty slot. Never interpolate
            // an absent sample or switch a sleeping RX trace to the 680M.
            let values = points.iter().rev().take(32).filter_map(|p| p.value);
            let (lo, hi) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(v), hi.max(v))
            });
            let mut bars = Row::new()
                .width(Fill)
                .spacing(2)
                .height(13)
                .align_y(iced::Bottom);
            for point in points.iter().skip(points.len().saturating_sub(32)) {
                let height = point
                    .value
                    .map(|v| 3.0 + 10.0 * (v - lo) / (hi - lo).max(1.0))
                    .unwrap_or(0.0);
                let color = if self.now.saturating_duration_since(point.at).as_secs() < 2 {
                    MINT
                } else {
                    Color::from_rgb8(58, 116, 94)
                };
                bars = bars.push(
                    container(space().height(height as f32))
                        .width(Fill)
                        .style(move |_| container::background(color)),
                );
            }
            content = content.push(bars);
        }

        if let Err(reason) = &field.value {
            // Compact groups repeat the same device failure. Keep its detailed
            // path and OS message available without obscuring other sensors.
            if self.sources || reason.len() < 75 {
                content = content.push(text(reason.clone()).size(11).color(MUTED));
            }
        }
        if reading.stale {
            if let Some(age) = reading.last_good_age {
                content = content.push(caption(format!(
                    "Last good sample  {:.1} s ago",
                    age.as_secs_f32()
                )));
            }
        }
        if self.sources {
            content = content.push(caption(format!(
                "{} · {:.1} s ago",
                field.source,
                reading.age.as_secs_f32()
            )));
        }
        content.into()
    }
}

fn rate(hz: u8) -> Element<'static, Message> {
    let mut buttons = Row::new().spacing(6);
    for n in 1..=5 {
        buttons = buttons.push(
            button(text(n).size(13).align_x(Center).width(Fill))
                .width(Fill)
                .padding([7, 4])
                .style(action(n == hz))
                .on_press(Message::Rate(n)),
        );
    }
    container(
        column![
            text("Shared sampling rate · Hz").color(WHITE).size(15),
            buttons,
            caption(format!(
                "CPU, GPU and fans · {:.0} ms · this session",
                1000.0 / hz as f32
            ))
        ]
        .spacing(10),
    )
    .padding(14)
    .width(Fill)
    .style(|_| box_style(PANEL, LINE))
    .into()
}

pub fn content(
    page: Page,
    surface: Surface,
    session: &Session,
    demand: Demand,
    sources: bool,
    wide: bool,
) -> Element<'static, Message> {
    let quick = surface == Surface::Quick;
    let snapshot = session.telemetry.snapshot();
    let store = snapshot.as_ref();
    let now = Instant::now();
    if page == Page::Dashboard && !sources {
        return crate::dashboard::content(&snapshot, session, surface, now, demand, wide);
    }
    let view = View {
        store,
        now,
        demand,
        quick,
        sources,
    };
    let mut top = column![
        row![
            text(page.label())
                .size(if quick { 21 } else { 27 })
                .color(WHITE),
            space::horizontal(),
            button(text(if sources { "Hide sources" } else { "Sources" }).size(12))
                .style(action(sources))
                .on_press(Message::Sources(surface))
                .padding([6, 10])
        ]
        .align_y(Center)
    ]
    .spacing(7);
    let status = store
        .reading("system.helper", now, demand)
        .map(|r| display("system.helper", &r).0)
        .unwrap_or_else(|| "Checking".into());
    top = top.push(
        row![
            text(format!("App profile · {}", session.profiles.current().name))
                .size(12)
                .color(MINT),
            space::horizontal(),
            text(format!("Helper · {status}")).size(12).color(MUTED)
        ]
        .align_y(Center),
    );
    let mut summary = format!(
        "{} · {} Hz · Sample {}",
        session.telemetry.mode().label(),
        session.hz,
        store.sample_number()
    );
    if matches!(page, Page::Dashboard | Page::Processor) {
        if let Some((age, stale)) = store.apu_age(now, demand) {
            summary.push_str(&format!(
                " · APU {:.1} s{}",
                age.as_secs_f32(),
                if stale { " stale" } else { "" }
            ));
        } else if store.reading("apu.core.value", now, demand).is_some() {
            summary.push_str(" · APU unavailable");
        }
    }
    if page == Page::Graphics {
        if let Some(r) = store.reading("rx.status", now, demand) {
            summary.push_str(&format!(" · GPUs {:.1} s", r.age.as_secs_f32()));
        }
        if let Some(r) = store.reading("rx.mode", now, demand) {
            summary.push_str(&format!(" · Details {:.1} s", r.age.as_secs_f32()));
        }
    }
    top = top.push(caption(summary));
    let mut cards: Vec<Element<'static, Message>> = Vec::new();
    if page == Page::Settings {
        cards.push(rate(session.hz));
    }
    for section in store.sections(page, quick) {
        let mut header = row![text(section.name).size(15).color(WHITE)].align_y(Center);
        if page == Page::Graphics
            && section
                .keys
                .iter()
                .any(|k| matches!(*k, "igpu.mode" | "rx.mode"))
        {
            header = header.push(space::horizontal()).push(
                button(text("Refresh").size(12))
                    .style(action(false))
                    .on_press(Message::RefreshGraphics)
                    .padding([6, 10]),
            );
        }
        let mut lines = column![header].spacing(11);
        for key in section.keys {
            if key == "asus.gpu_mode" {
                lines = lines.push(view.gpu_mode());
            } else {
                lines = lines.push(view.field(key));
            }
        }
        if section.name == "Supplemental limits" {
            lines = lines.push(caption(
                "PROCHOT and behavior commands have no confirmed readback.",
            ));
        }
        cards.push(
            container(lines)
                .padding(if quick { 13 } else { 16 })
                .width(Fill)
                .style(|_| box_style(PANEL, LINE))
                .into(),
        );
    }
    let layout: Element<'static, Message> = if cards.is_empty() {
        caption("Waiting for the first sample…").into()
    } else if wide {
        let (mut left, mut right) = (
            Column::new().spacing(12).width(Fill),
            Column::new().spacing(12).width(Fill),
        );
        for (index, card) in cards.into_iter().enumerate() {
            if index % 2 == 0 {
                left = left.push(card)
            } else {
                right = right.push(card)
            }
        }
        row![left, right].spacing(12).into()
    } else {
        Column::with_children(cards).spacing(12).width(Fill).into()
    };
    column![top, layout].spacing(14).width(Fill).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_firmware_is_distinct_from_off_or_an_ordinary_failed_sensor() {
        let field = crate::telemetry::Field {
            label: "test".into(),
            unit: String::new(),
            source: "fixture".into(),
            value: Err("No reading".into()),
        };
        let r = Reading {
            field: &field,
            age: std::time::Duration::ZERO,
            stale: false,
            last_good_age: None,
        };
        for key in ["asus.gpu_mode", "asus.sag", "asus.panel_od"] {
            assert_eq!(display(key, &r).0, "Unknown");
        }
        assert_eq!(display("rx.power", &r).0, "Unavailable");
        assert_eq!(device_label("asus.panel_od", 0.), Some("Off"));
        assert_eq!(device_label("asus.panel_od", 1.), Some("On"));
        assert_eq!(device_label("keyboard.effect", 10.), Some("Strobing"));
        assert_eq!(device_label("keyboard.speed", 2.), Some("Fast"));
    }
}
