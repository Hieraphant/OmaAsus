//! Reconcile real Iced widget trees between events, just as a resize or an
//! app redraw would. No compositor, data acquisition or device is required.
use super::*;
use crate::{App, Surface};
use iced::{
    Event, Point, Renderer, Size,
    advanced::{Layout, Shell, clipboard, layout, mouse, widget::Tree},
    keyboard::{
        self, Key, Location, Modifiers,
        key::{Code, Physical},
    },
};

/// Dispatch events at one point of a freshly laid out widget, reusing its state.
fn dispatch(
    mut tile: Tile,
    tree: &mut Tree,
    renderer: &Renderer,
    width: f32,
    cursor: impl FnOnce(&layout::Node) -> Point,
    events: impl FnOnce(Point) -> Vec<Event>,
) -> Vec<Message> {
    tree.diff(tile.as_widget());
    let widget = tile.as_widget_mut();
    let limits = layout::Limits::new(Size::ZERO, Size::new(width, 4000.));
    let node = widget.layout(tree, renderer, &limits);
    let cursor = cursor(&node);
    let mut messages = vec![];
    for event in events(cursor) {
        widget.update(
            tree,
            &event,
            Layout::new(&node),
            mouse::Cursor::Available(cursor),
            renderer,
            &mut clipboard::Null,
            &mut Shell::new(&mut messages),
            &node.bounds(),
        );
    }
    messages
}

fn digit(s: &str) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Character(s.into()),
        modified_key: Key::Character(s.into()),
        physical_key: Physical::Code(if s == "6" { Code::Digit6 } else { Code::Digit7 }),
        location: Location::Standard,
        modifiers: Modifiers::empty(),
        text: Some(s.into()),
        repeat: false,
    })
}

#[test]
fn typing_survives_column_changes_in_both_directions() {
    let renderer = Renderer::new(Font::DEFAULT, iced::Pixels(16.));
    let mut app = App::default();
    let key = SETTINGS[2].key(); // PPT slow
    let mut state = Tree::empty();
    let mut expected = String::new();
    for width in [490., 530., 860., 560., 450., 280., 490.] {
        let v = View {
            store: &app.session.telemetry.snapshot(),
            now: std::time::Instant::now(),
            demand: app.demand(),
            quick: true,
            width,
            session: &app.session,
            surface: Surface::Quick,
            folds: &app.quick.folds,
        };
        let first = expected.is_empty();
        let digit_text = if first { "6" } else { "7" };
        let messages = dispatch(
            power_grid(&v, width),
            &mut state,
            &renderer,
            width,
            |layout| {
                let cell = layout.children()[2].bounds();
                Point::new(cell.x + 20., cell.y + 36.)
            },
            |_| {
                let mut events = vec![];
                if first {
                    events.push(Event::Mouse(mouse::Event::ButtonPressed(
                        mouse::Button::Left,
                    )));
                    events.push(Event::Mouse(mouse::Event::ButtonReleased(
                        mouse::Button::Left,
                    )));
                }
                events.push(digit(digit_text));
                events
            },
        );
        expected.push_str(digit_text);
        assert_eq!(messages, [edit(&key, &expected)], "grid width {width}");
        app.session.edit(key.clone(), expected.clone());
    }
}

#[test]
fn first_frequency_drag_continues_even_across_the_live_value() {
    let renderer = Renderer::new(Font::DEFAULT, iced::Pixels(16.));
    for key in [FLOOR, CEILING] {
        let mut state = Tree::empty();
        let mut draft = String::new();
        for (i, x) in [65., 128., 200., 315.].into_iter().enumerate() {
            let field = frequency(
                key,
                "2200 MHz".into(),
                Some(2200.),
                Some((400, 4000)),
                &draft,
            );
            let messages = dispatch(
                field,
                &mut state,
                &renderer,
                400.,
                |layout| Point::new(x, layout.children().last().unwrap().bounds().center_y()),
                |position| {
                    vec![Event::Mouse(if i == 0 {
                        mouse::Event::ButtonPressed(mouse::Button::Left)
                    } else {
                        mouse::Event::CursorMoved { position }
                    })]
                },
            );
            let [Message::Edit(changed, value)] = messages.as_slice() else {
                panic!("Lost slider gesture at {x} px: {messages:?}");
            };
            assert_eq!(changed, key);
            assert_eq!(value.is_empty(), i == 2);
            draft.clone_from(value);
        }
    }
}
