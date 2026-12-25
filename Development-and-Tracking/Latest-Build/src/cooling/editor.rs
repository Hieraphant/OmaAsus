//! Widget state holds only the active gesture and selection. Neither painting
//! nor a pointer move publishes messages or mutates the shared profile.
use super::{Curve, Fan};
use crate::panel::{LINE, MINT, MUTED, Message, Tile, WHITE};
use iced::{
    Color, Element, Event, Fill, Font, Length, Point, Rectangle, Renderer, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, renderer,
        widget::{Tree, tree},
    },
    keyboard::{self, Key, key::Named},
    window,
};
use iced_tiny_skia::graphics::geometry::{Frame, LineJoin, Path, Renderer as _, Stroke, Text};

pub(super) fn plot(fan: Fan, profile: &str, points: Curve, compact: bool, busy: bool) -> Tile {
    Element::new(Editor {
        fan,
        profile: profile.to_owned(),
        points,
        busy,
        height: if compact { 251. } else { 348. },
    })
}

struct Editor {
    fan: Fan,
    profile: String,
    points: Curve,
    busy: bool,
    height: f32,
}

struct Drag {
    start: Point,
    draft: Curve,
}

struct State {
    key: &'static str,
    profile: String,
    original: Curve,
    selected: usize,
    focused: bool,
    drag: Option<Drag>,
}

// The plot, pointer mapping, labels and eight selectable cells share one layout.
struct Chart {
    area: Rectangle,
    cells_y: f32,
    cell: f32,
}

impl Chart {
    fn new(bounds: Rectangle) -> Self {
        Self {
            area: Rectangle {
                x: 37.,
                y: 36.,
                width: (bounds.width - 54.).max(1.),
                height: (bounds.height - 109.).max(1.),
            },
            cells_y: bounds.height - 40.,
            cell: bounds.width / 8.,
        }
    }
    fn position(&self, (t, d): (u8, u8)) -> Point {
        Point::new(
            self.area.x + self.area.width * (t as f32 / 100.),
            self.area.y + self.area.height * ((100 - d) as f32 / 100.),
        )
    }
    fn nearest(&self, points: Curve, at: Point) -> Option<usize> {
        points
            .0
            .iter()
            .map(|&pair| at.distance(self.position(pair)))
            .enumerate()
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .filter(|(_, d)| *d <= 24.)
            .map(|(i, _)| i)
    }
    fn shifted(&self, points: Curve, i: usize, delta: Vector) -> Curve {
        let (t, d) = points.0[i];
        points.moved(
            i,
            (t as f32 + delta.x * 100. / self.area.width).round() as i16,
            (d as f32 - delta.y * 100. / self.area.height).round() as i16,
        )
    }
    fn paint(&self, frame: &mut Frame<Renderer>, curve: Curve, selected: usize) {
        let (t, d) = curve.0[selected];
        let w = frame.width();
        let label = |frame: &mut Frame<Renderer>, x, y, content: String, size: f32, color| {
            frame.fill_text(Text {
                content,
                position: Point::new(x, y),
                color,
                size: size.into(),
                font: Font::MONOSPACE,
                ..Default::default()
            });
        };
        label(frame, 0., 0., "FAN CURVE".into(), 11., MUTED);
        label(
            frame,
            (w - 151.).max(72.),
            0.,
            format!("Point {} · {t}°C → {d}%", selected + 1),
            12.,
            MINT,
        );

        let grid = Path::new(|path| {
            for i in (0..=100).step_by(10) {
                path.move_to(self.position((i, 0)));
                path.line_to(self.position((i, 100)));
                path.move_to(self.position((0, i)));
                path.line_to(self.position((100, i)));
            }
        });
        frame.stroke(&grid, Stroke::default().with_width(0.8).with_color(LINE));
        for i in (0..=100).step_by(20) {
            let p = self.position((i, i));
            label(frame, 1., p.y - 7., format!("{i:>3}%"), 11., MUTED);
            label(
                frame,
                p.x - 14.,
                self.position((0, 0)).y + 7.,
                format!("{i:>3}°C"),
                11.,
                MUTED,
            );
        }

        let knobs = curve.0.map(|pair| self.position(pair));
        let trace = |fill| {
            Path::new(|p| {
                p.move_to(self.position((0, curve.0[0].1)));
                for knob in knobs {
                    p.line_to(knob);
                }
                p.line_to(self.position((100, curve.0[7].1)));
                if fill {
                    p.line_to(self.position((100, 0)));
                    p.line_to(self.position((0, 0)));
                    p.close();
                }
            })
        };
        frame.fill(&trace(true), Color { a: 0.095, ..MINT });
        frame.stroke(
            &trace(false),
            Stroke::default()
                .with_width(2.4)
                .with_color(MINT)
                .with_line_join(LineJoin::Round),
        );
        for (i, point) in knobs.into_iter().enumerate() {
            let active = i == selected;
            if !active {
                frame.fill(&Path::circle(point, 4.8), WHITE);
                frame.fill(&Path::circle(point, 2.7), LINE);
            }
            let x = self.cell * i as f32;
            let (t, d) = curve.0[i];
            frame.fill_rectangle(
                Point::new(x + 1., self.cells_y),
                Size::new((self.cell - 3.).max(1.), 39.),
                if active { MINT } else { LINE },
            );
            let ink = if active { crate::ui::BACKGROUND } else { WHITE };
            let size = if self.cell < 39. { 10. } else { 12. };
            let left = x + (self.cell - size * 3.) / 2.;
            label(
                frame,
                left,
                self.cells_y + 4.,
                format!("{t:>3}°C"),
                size,
                ink,
            );
            label(
                frame,
                left,
                self.cells_y + 20.,
                format!("{d:>3}%"),
                size,
                ink,
            );
        }
        let focus = knobs[selected];
        frame.fill(&Path::circle(focus, 11.), Color { a: 0.25, ..MINT });
        frame.fill(&Path::circle(focus, 6.), MINT);
        frame.fill(&Path::circle(focus, 3.), WHITE);
    }
}

impl Widget<Message, Theme, Renderer> for Editor {
    fn size(&self) -> Size<Length> {
        Size::new(Fill, Length::Fixed(self.height))
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Fill, Length::Fixed(self.height))
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State {
            key: self.fan.key,
            profile: self.profile.clone(),
            original: self.points,
            selected: 0,
            focused: false,
            drag: None,
        })
    }
    fn diff(&self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();
        if state.key != self.fan.key || state.profile != self.profile {
            tree.state = self.state();
        } else if self.busy || state.original != self.points {
            // A simultaneous edit in the other window invalidates this gesture.
            state.drag = None;
            state.original = self.points;
        }
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        if self.busy && !matches!(event, Event::Window(window::Event::Unfocused)) {
            // Never queue a second edit while the session applies a previous
            // change, including a gesture begun in the other window.
            state.drag = None;
            return;
        }
        let bounds = layout.bounds();
        let chart = Chart::new(bounds);
        let mut commit = None;
        match event {
            Event::Window(window::Event::Unfocused) => {
                state.drag = None;
                state.focused = false;
                shell.request_redraw();
                return;
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                state.focused = false;
                let Some(at) = cursor
                    .position_in(bounds)
                    .filter(|_| cursor.is_over(*viewport))
                else {
                    return;
                };
                if at.y >= chart.cells_y {
                    state.selected = ((at.x / chart.cell) as usize).min(7);
                } else if let Some(i) = chart.nearest(self.points, at) {
                    state.selected = i;
                    state.drag = Some(Drag {
                        start: at,
                        draft: self.points,
                    });
                } else {
                    return;
                }
                state.focused = true;
            }
            Event::Mouse(
                mouse::Event::CursorMoved { .. }
                | mouse::Event::ButtonReleased(mouse::Button::Left),
            ) if state.drag.is_some() => {
                if let Some(drag) = state.drag.as_mut()
                    && let Some(at) = cursor.land().position_from(bounds.position())
                {
                    drag.draft = chart.shifted(self.points, state.selected, at - drag.start);
                }
                if matches!(event, Event::Mouse(mouse::Event::ButtonReleased(_))) {
                    commit = state.drag.take().map(|d| d.draft);
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(key),
                ..
            }) if state.focused => {
                if *key == Named::Escape {
                    state.drag = None;
                    state.focused = false;
                } else if state.drag.is_none() {
                    let (dx, dy) = match key {
                        Named::ArrowLeft => (-1, 0),
                        Named::ArrowRight => (1, 0),
                        Named::ArrowUp => (0, 1),
                        Named::ArrowDown => (0, -1),
                        _ => return,
                    };
                    let (t, d) = self.points.0[state.selected];
                    commit = Some(self.points.moved(
                        state.selected,
                        i16::from(t) + dx,
                        i16::from(d) + dy,
                    ));
                }
            }
            _ => return,
        }
        if let Some(curve) = commit.filter(|points| *points != self.points) {
            shell.publish(self.fan.save(curve.saved()));
        }
        shell.request_redraw();
        shell.capture_event();
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if self.busy {
            return mouse::Interaction::None;
        }
        if tree.state.downcast_ref::<State>().drag.is_some() {
            return mouse::Interaction::Grabbing;
        }
        let chart = Chart::new(layout.bounds());
        if let Some(at) = cursor
            .position_in(layout.bounds())
            .filter(|_| cursor.is_over(*viewport))
        {
            if at.y >= chart.cells_y {
                return mouse::Interaction::Pointer;
            }
            if chart.nearest(self.points, at).is_some() {
                return mouse::Interaction::Grab;
            }
        }
        mouse::Interaction::None
    }
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.width < 120. || !bounds.intersects(viewport) {
            return;
        }
        let state = tree.state.downcast_ref::<State>();
        let mut frame = Frame::new(renderer, bounds.size());
        let points = state.drag.as_ref().map_or(self.points, |d| d.draft);
        Chart::new(bounds).paint(&mut frame, points, state.selected);
        renderer.with_translation(Vector::new(bounds.x, bounds.y), |r| {
            r.draw_geometry(frame.into_geometry())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_transform_picks_nearest_even_after_compression_and_handles_pointer_delta() {
        for w in [320., 860.] {
            let chart = Chart::new(Rectangle::with_size(Size::new(w, 280.)));
            let curve = super::super::PRESETS[1].1.moved(0, 100, 100);
            for (i, pair) in curve.0.into_iter().enumerate() {
                let knob = chart.position(pair);
                assert_eq!(chart.nearest(curve, knob), Some(i));
                assert_eq!(chart.shifted(curve, i, Vector::ZERO), curve);
            }
            let dest = chart.position((40, 0));
            assert_eq!(
                chart.shifted(curve, 7, dest - chart.position(curve.0[7])).0[7],
                (40, 0)
            );
        }
    }

    #[test]
    fn translated_drag_commits_only_once_on_release_and_cancels_on_focus_loss() {
        use super::super::{FANS, PRESETS};
        use iced_tiny_skia::graphics::core::clipboard;
        let renderer = Renderer::new(Font::DEFAULT, iced::Pixels(16.));
        let mut editor = Editor {
            fan: FANS[1],
            profile: "Balanced".into(),
            points: PRESETS[1].1,
            busy: false,
            height: 251.,
        };
        let node = layout::Node::new(Size::new(330., editor.height));
        let offset = Vector::new(137., 248.);
        let layout = Layout::with_offset(offset, &node);
        let mut tree = Tree::empty();
        tree.state = editor.state();
        let chart = Chart::new(layout.bounds());
        let origin = chart.position(editor.points.0[0]) + offset;
        let top = chart.position((30, 100)) + offset;
        let mut send = |event: Event, position: Point, busy: bool| {
            editor.busy = busy;
            let mut msgs = Vec::new();
            editor.update(
                &mut tree,
                &event,
                layout,
                mouse::Cursor::Available(position),
                &renderer,
                &mut clipboard::Null,
                &mut Shell::new(&mut msgs),
                &layout.bounds(),
            );
            msgs
        };
        let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let moved = Event::Mouse(mouse::Event::CursorMoved { position: top });
        let release = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
        assert!(send(press.clone(), origin, false).is_empty());
        assert!(send(moved.clone(), top, false).is_empty());
        assert!(send(Event::Window(window::Event::Unfocused), top, false).is_empty());
        assert!(send(release.clone(), top, false).is_empty());
        assert!(send(press.clone(), origin, false).is_empty());
        assert!(send(moved.clone(), top, true).is_empty());
        assert!(send(release.clone(), top, false).is_empty());
        assert!(send(press, origin, false).is_empty());
        assert!(send(moved, top, false).is_empty());
        assert_eq!(
            send(release.clone(), top, false),
            vec![FANS[1].save(PRESETS[1].1.moved(0, 30, 100).saved())]
        );
        assert!(send(release, top, false).is_empty());
    }
}
