//! The frame owns the shared status strip. Pages are deliberately empty in H001.
use iced::{
    Border, Center, Color, Element, Fill, Font, Theme, color,
    widget::{Column, Row, button, column, container, responsive, row, scrollable, space, text},
};

use super::{Message, Page, Session, Surface};

const BACKGROUND: Color = color!(0x0b1412);
const PANEL: Color = color!(0x121f1b);
const LINE: Color = color!(0x2a4038);
const MINT: Color = color!(0x77d8b1);
const WHITE: Color = color!(0xeff2e5);
const MUTED: Color = color!(0xa1b8ae);
const AMBER: Color = color!(0xf2c98d);

fn box_style(background: Color, border: Color) -> container::Style {
    container::Style {
        background: Some(background.into()),
        border: Border {
            width: 1.,
            radius: 10.into(),
            color: border,
        },
        ..Default::default()
    }
}

fn action(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, fg) = match (active, status) {
            (_, button::Status::Pressed) => (color!(0x52b28c), BACKGROUND),
            (true, _) => (MINT, BACKGROUND),
            (_, button::Status::Hovered) => (LINE, WHITE),
            _ => (PANEL, MUTED),
        };
        button::Style {
            background: Some(bg.into()),
            text_color: fg,
            border: Border {
                radius: 6.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

fn caption(value: impl Into<String>) -> iced::widget::Text<'static> {
    text(value.into())
        .font(Font::MONOSPACE)
        .size(11)
        .color(MUTED)
}

fn header(quick: bool, tray_missing: bool) -> Element<'static, Message> {
    let mut bars = Row::new().spacing(3).align_y(iced::Bottom);
    for height in [13, 23, 18] {
        bars = bars.push(
            container(space().width(5).height(height)).style(|_| container::background(MINT)),
        );
    }
    let mut line = row![
        bars,
        text("OmaAsus")
            .size(if quick { 17 } else { 21 })
            .color(WHITE)
    ]
    .spacing(if quick { 6 } else { 10 })
    .align_y(Center);
    if !quick {
        line = line.push(caption("FA617NT"));
    }
    line = line.push(space::horizontal());
    if tray_missing {
        line = line.push(
            button(text("Quit").size(13))
                .padding([8, 10])
                .style(action(false))
                .on_press(Message::Quit),
        );
    }
    let (label, message) = if quick {
        ("Open main window", Message::ExpandQuick)
    } else {
        ("Toggle Quick", Message::ToggleQuick)
    };
    line.push(
        button(text(label).size(13))
            .padding([8, if quick { 7 } else { 12 }])
            .style(action(false))
            .on_press(message),
    )
    .into()
}

fn tabs(surface: Surface, active: Page) -> Element<'static, Message> {
    let quick = surface == Surface::Quick;
    let mut rows = Column::new().spacing(5);
    for chunk in Page::ALL.chunks(if quick { 3 } else { 6 }) {
        let mut line = Row::new().spacing(5);
        for &page in chunk {
            let label = text(page.label())
                .size(if quick { 13 } else { 15 })
                .width(Fill)
                .align_x(Center);
            line = line.push(
                button(label)
                    .padding([10, 2])
                    .width(Fill)
                    .style(action(active == page))
                    .on_press(Message::Navigate(surface, page)),
            );
        }
        rows = rows.push(line);
    }
    rows.into()
}

fn page_body(page: Page) -> Element<'static, Message> {
    // Both surfaces dispatch through this slot as individual editors are added.
    match page {
        Page::Dashboard
        | Page::Processor
        | Page::Graphics
        | Page::Cooling
        | Page::Asus
        | Page::Settings => space::vertical().into(),
    }
}

fn metric(
    label: &'static str,
    value: u16,
    unit: &'static str,
    quick: bool,
) -> Element<'static, Message> {
    column![
        caption(label),
        row![
            text(value).size(if quick { 20 } else { 27 }).color(WHITE),
            text(unit).size(13).color(MUTED)
        ]
        .align_y(Center)
        .spacing(5),
    ]
    .spacing(4)
    .width(Fill)
    .into()
}

fn telemetry(session: &Session, quick: bool) -> Element<'static, Message> {
    let s = session.sample;
    let metrics = [
        ("CPU Tctl", s.cpu_tctl_c, "°C"),
        ("RX 7700S edge", s.rx_edge_c, "°C"),
        ("CPU fan", s.cpu_fan_rpm, "rpm"),
        ("GPU fan", s.gpu_fan_rpm, "rpm"),
    ];
    let mut strip = column![
        row![
            text("Simulated telemetry").size(14).color(AMBER),
            space::horizontal(),
            caption(format!("SAMPLE  {:04}", s.number)),
        ]
        .align_y(Center)
    ]
    .spacing(14);
    for chunk in metrics.chunks(if quick { 2 } else { 4 }) {
        let mut line = Row::new().spacing(12);
        for &(label, value, unit) in chunk {
            line = line.push(metric(label, value, unit, quick));
        }
        strip = strip.push(line);
    }
    container(strip)
        .padding(if quick { 14 } else { 22 })
        .style(|_| box_style(PANEL, LINE))
        .into()
}

pub fn shell(
    surface: Surface,
    page: Page,
    session: &Session,
    tray_missing: bool,
) -> Element<'_, Message> {
    let quick = surface == Surface::Quick;
    let gap = if quick { 12 } else { 22 };
    let status = if tray_missing {
        "Hardware helper off · No tray"
    } else {
        "Hardware helper off"
    };
    let workspace = responsive(move |size| {
        let profile = row![
            caption("Profile"),
            text(session.profile.label()).size(13).color(MINT)
        ]
        .spacing(7)
        .align_y(Center);
        let workspace = column![
            row![
                text(page.label())
                    .size(if quick { 21 } else { 28 })
                    .color(WHITE),
                space::horizontal(),
                profile
            ]
            .align_y(Center),
            page_body(page),
            telemetry(session, quick),
            caption(status),
        ]
        .spacing(gap);
        // Keep navigation fixed and reserve room for the scrollbar on short windows.
        if size.height < 270.0 {
            scrollable(workspace).spacing(6).height(Fill).into()
        } else {
            workspace.height(Fill).into()
        }
    });
    let frame = column![header(quick, tray_missing), tabs(surface, page), workspace,]
        .spacing(gap)
        .padding(if quick { 14 } else { 28 })
        .max_width(1440);
    container(frame)
        .center_x(Fill)
        .height(Fill)
        .style(|_| container::background(BACKGROUND))
        .into()
}
