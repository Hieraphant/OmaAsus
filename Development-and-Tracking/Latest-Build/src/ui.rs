//! Main and Quick share the same page frame and visual language.
use iced::{
    Border, Center, Color, Element, Fill, Font, Theme, color,
    widget::{
        Column, Row, button, column, container, responsive, row, scrollable, slider, space, text,
        text_input,
    },
};

use super::{Message, Page, Session, Surface};

pub(crate) const BACKGROUND: Color = color!(0x0b1412);
pub(crate) const PANEL: Color = color!(0x121f1b);
pub(crate) const LINE: Color = color!(0x2a4038);
pub(crate) const MINT: Color = color!(0x77d8b1);
pub(crate) const WHITE: Color = color!(0xeff2e5);
pub(crate) const MUTED: Color = color!(0xa1b8ae);
pub(crate) const AMBER: Color = color!(0xf2c98d);

// Tiny-skia clears just the damaged pixels in the window color. A screen-
// sized background quad would have to be rasterized again under a clip
// for every separate reading or plot that changed. Keep the regular Dark
// widget colors. When Quick opacity is edited while the window is open,
// switch to an explicit background quad. That invalidates both alternating
// back buffers, even if only the first saw the window clear color change.
pub(crate) fn theme(app: &crate::App, id: iced::window::Id) -> Theme {
    let mut palette = Theme::Dark.palette();
    palette.background = if !app.is_quick(id) {
        BACKGROUND
    } else if app.session.quick.opacity == app.quick_open_opacity {
        BACKGROUND.scale_alpha(f32::from(app.quick_open_opacity) / 100.)
    } else {
        Color::TRANSPARENT
    };
    Theme::custom_with_fn("OmaAsus", palette, |_| *Theme::Dark.extended_palette())
}

pub(crate) fn box_style(background: Color, border: Color) -> container::Style {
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

pub(crate) fn action(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, fg) = match (active, status) {
            (false, button::Status::Disabled) => (BACKGROUND.scale_alpha(0.5), color!(0x80928a)),
            (_, button::Status::Pressed) => (color!(0x52b28c), BACKGROUND),
            (true, _) => (MINT, BACKGROUND),
            (_, button::Status::Hovered) => (LINE, WHITE),
            _ => (color!(0x21372f), WHITE),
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

pub(crate) fn rail(theme: &Theme, status: slider::Status) -> slider::Style {
    let mut style = slider::default(theme, status).with_circular_handle(6);
    style.rail.backgrounds = (MINT.into(), LINE.into());
    style.handle.background = WHITE.into();
    style
}
pub(crate) fn field(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let mut style = text_input::default(theme, status);
    style.background = BACKGROUND.into();
    style.value = WHITE;
    style.placeholder = MUTED;
    style.border.color = if matches!(status, text_input::Status::Focused { .. }) {
        MINT
    } else {
        LINE
    };
    style
}

pub(crate) fn caption(value: impl Into<String>) -> iced::widget::Text<'static> {
    text(value.into())
        .font(Font::MONOSPACE)
        .size(11)
        .color(MUTED)
}

fn header(quick: bool, tray_missing: bool, helper: Option<String>) -> Element<'static, Message> {
    let mut bars = Row::new().spacing(3).align_y(iced::Bottom);
    for height in [13, 23, 18] {
        bars = bars.push(
            container(space().width(5).height(height)).style(|_| container::background(MINT)),
        );
    }
    let mut line = row![
        bars,
        column![
            text("OmaAsus")
                .size(if quick { 14 } else { 21 })
                .color(WHITE)
        ]
        .extend(helper.map(|status| {
            let ink = if status == "Running" { MINT } else { MUTED };
            text(format!("Helper · {status}"))
                .size(10)
                .color(ink)
                .into()
        }))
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
    line = line.push(
        button(text(label).size(13))
            .padding([8, if quick { 7 } else { 12 }])
            .style(action(false))
            .on_press(message),
    );
    if quick {
        line = line.push(
            button(text("×").size(17))
                .style(action(false))
                .padding([5, 8])
                .on_press(Message::ToggleQuick),
        );
    }
    line.into()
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
                    .padding([8, 2])
                    .width(Fill)
                    .style(action(active == page))
                    .on_press(Message::Navigate(surface, page)),
            );
        }
        rows = rows.push(line);
    }
    rows.into()
}

pub fn shell<'a>(
    surface: Surface,
    page: Page,
    session: &'a Session,
    demand: crate::telemetry::Demand,
    window: &'a crate::Window,
    tray_missing: bool,
) -> Element<'a, Message> {
    let quick = surface == Surface::Quick;
    let workspace = responsive(move |size| {
        let body = if page == Page::Dashboard || window.sources {
            crate::readings::content(
                page,
                surface,
                session,
                demand,
                window.sources,
                size.width >= 760.,
            )
        } else {
            crate::panel::content(
                page,
                surface,
                session,
                demand,
                (size.width - 16.).max(280.),
                &window.folds,
            )
        };
        scrollable(body)
            .id(surface.scroll_id())
            .spacing(6)
            .height(Fill)
            .width(Fill)
            .into()
    });
    let helper = quick.then(|| {
        let store = session.snapshot();
        store
            .reading("system.helper", session.frame_time(), demand)
            .map(|r| crate::readings::display("system.helper", &r).0)
            .unwrap_or_else(|| "Checking".to_string())
    });
    // Append the warning after the scrollable so that an error or recovery
    // never changes the widget index of the active text inputs.
    let warning = session.error.as_ref().map(|message| {
        container(scrollable(text(message.clone()).size(12).color(AMBER).width(Fill)).spacing(5))
            .max_height(46)
            .width(Fill)
    });
    let frame = column![
        header(quick, tray_missing, helper),
        tabs(surface, page),
        workspace
    ]
    .extend(warning.map(Element::from))
    .spacing(if quick { 8 } else { 12 })
    .padding(if quick { 12 } else { 18 })
    .max_width(1440);
    let screen: Element<_, _> = container(frame)
        .center_x(Fill)
        .height(Fill)
        .style(move |theme: &Theme| {
            if quick && theme.palette().background == Color::TRANSPARENT {
                container::background(BACKGROUND.scale_alpha(session.quick.opacity as f32 / 100.))
            } else {
                container::Style::default()
            }
        })
        .into();
    if session.qa_marker && session.telemetry.mode() == &crate::telemetry::Mode::Simulation {
        let sample = session.snapshot();
        if let Some(point) = sample.trace("cpu.tctl").and_then(|t| t.back()) {
            use std::time::{SystemTime, UNIX_EPOCH};
            let sampled = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .saturating_sub(point.at.elapsed())
                .as_millis() as u64;
            let stamp =
                0xd5 | ((sample.sample_number() & 0xffff) << 8) | ((sampled & 0xffffff) << 24);
            let marker = Row::with_children((0..48).map(|n| {
                let ink = if stamp & (1 << n) != 0 {
                    Color::WHITE
                } else {
                    Color::BLACK
                };
                container(space().width(4).height(4))
                    .style(move |_| container::background(ink))
                    .into()
            }));
            return iced::widget::stack![screen, marker].into();
        }
    }
    screen
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::{
        Font, Pixels, Renderer, Size,
        advanced::{Layout, Renderer as _, layout, mouse, renderer, widget::Tree},
    };

    #[test]
    fn main_paints_only_damaged_background_and_quick_retains_its_opacity() {
        let mut app = crate::App::default();
        app.session.quick.opacity = 65;
        for (quick, adjusted, size) in [
            (false, false, Size::new(1100., 700.)),
            (true, false, Size::new(460., 510.)),
            (true, true, Size::new(460., 510.)),
        ] {
            app.quick_open_opacity = if adjusted { 85 } else { 65 };
            let id = iced::window::Id::unique();
            if quick {
                app.quick.id = Some(id);
            } else {
                app.main.id = Some(id);
            }
            let theme = theme(&app, id);
            assert_eq!(theme.extended_palette(), Theme::Dark.extended_palette());
            let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.));
            let mut view = app.view(id);
            let mut tree = Tree::empty();
            tree.diff(view.as_widget());
            let widget = view.as_widget_mut();
            let node = widget.layout(&mut tree, &renderer, &layout::Limits::new(Size::ZERO, size));
            renderer.reset(node.bounds());
            widget.draw(
                &tree,
                &mut renderer,
                &theme,
                &renderer::Style::default(),
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &node.bounds(),
            );
            let layers = renderer.layers();
            let mut fills = layers
                .iter()
                .flat_map(|l| &l.quads)
                .filter(|(q, _)| q.bounds == node.bounds())
                .map(|(_, b)| b);
            if adjusted {
                assert_eq!(theme.palette().background, Color::TRANSPARENT);
                assert_eq!(
                    fills.next(),
                    Some(&iced::Background::Color(BACKGROUND.scale_alpha(0.65)))
                );
            } else if quick {
                assert_eq!(theme.palette().background, BACKGROUND.scale_alpha(0.65));
            } else {
                assert_eq!(theme.palette().background, BACKGROUND);
            }
            assert_eq!(fills.next(), None);
        }
    }
}
