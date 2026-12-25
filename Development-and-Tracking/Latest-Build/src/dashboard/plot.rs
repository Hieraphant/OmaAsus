//! Paint history directly from the snapshot. Drawing a window never advances a series.
use super::{Message, Store, Tile};
use iced::{
    Color, Element, Event, Fill, Font, Length, Point, Rectangle, Renderer, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, renderer, widget::Tree,
    },
};
use iced_tiny_skia::graphics::geometry::{
    Frame, LineCap, LineJoin, Path, Renderer as _, Stroke, Text,
};
use std::{sync::Arc, time::Instant};

#[derive(Clone, Copy)]
pub(crate) enum Scale {
    Temperature,
    Load,
    Power,
}

impl Scale {
    fn limits(self, data: impl Iterator<Item = f64>) -> (f64, f64) {
        match self {
            Self::Temperature => {
                let (low, high) = data.fold((40_f64, 48_f64), |(lo, hi), v| (lo.min(v), hi.max(v)));
                (
                    ((low - 2.) / 5.).floor() * 5.,
                    ((high + 2.) / 5.).ceil() * 5.,
                )
            }
            Self::Load => (0., 100.),
            Self::Power => (
                0.,
                5. * (data.fold(0., f64::max) * 1.08 / 5.).ceil().max(5.),
            ),
        }
    }
}

struct Plot {
    store: Arc<Store>,
    lines: Vec<(&'static str, Color)>,
    scale: Scale,
    height: f32,
}

pub(crate) fn chart(
    store: &Arc<Store>,
    lines: &[(&'static str, Color)],
    scale: Scale,
    height: f32,
) -> Tile {
    Element::new(Plot {
        store: Arc::clone(store),
        lines: lines.to_vec(),
        scale,
        height,
    })
}

// Native traces share timestamps. RyzenAdj uses its own clock. Keep gaps
// in place instead of redistributing the good points across the plot.
fn x_fraction(at: Instant, first: Instant, last: Instant) -> f32 {
    let span = last.saturating_duration_since(first).as_secs_f32();
    if span == 0. {
        1.
    } else {
        at.saturating_duration_since(first).as_secs_f32() / span
    }
}

// Avoid stroking redundant joins along straight runs. Keep the range
// of slopes from the last emitted point which fit
// every intervening point to 1/8 logical pixel. Preserve each extremum and
// repeated timestamp. Inspection still addresses the complete input trace.
fn trace_lines(start: Point, points: impl Iterator<Item = Point>, mut line: impl FnMut(Point)) {
    let mut anchor = start;
    let mut prev = start;
    let mut range = f32::NEG_INFINITY..=f32::INFINITY;
    for next in points {
        let slope = (next.y - anchor.y) / (next.x - anchor.x);
        let turn = (next.y - prev.y) * (prev.y - anchor.y) < 0.;
        if prev.x <= anchor.x || next.x <= prev.x || turn || !range.contains(&slope) {
            if prev != anchor {
                line(prev);
            }
            anchor = prev;
            range = f32::NEG_INFINITY..=f32::INFINITY;
        }
        if next.x > anchor.x {
            let dx = next.x - anchor.x;
            let dy = next.y - anchor.y;
            range = range.start().max((dy - 0.125) / dx)..=range.end().min((dy + 0.125) / dx);
        }
        prev = next;
    }
    line(prev);
}

impl Plot {
    fn paint(&self, frame: &mut Frame<Renderer>, pointer: Option<Point>) {
        let (w, h) = (frame.width() - 10., frame.height() - 10.);
        let grid = Path::new(|path| {
            for i in 0..=2 {
                let y = 5. + h * i as f32 / 2.;
                path.move_to(Point::new(5., y));
                path.line_to(Point::new(w + 5., y));
            }
            for i in 1..4 {
                let x = 5. + w * i as f32 / 4.;
                path.move_to(Point::new(x, 2.));
                path.line_to(Point::new(x, h + 8.));
            }
        });
        frame.stroke(
            &grid,
            Stroke::default().with_width(0.8).with_color(super::GRID),
        );
        let samples = || {
            self.lines
                .iter()
                .filter_map(|(key, _)| self.store.trace(key))
        };
        let Some(first) = samples().filter_map(|v| v.front()).map(|s| s.at).min() else {
            return;
        };
        let Some(last) = samples().filter_map(|v| v.back()).map(|s| s.at).max() else {
            return;
        };
        let (bottom, top) = self
            .scale
            .limits(samples().flatten().filter_map(|p| p.value));
        for &(key, color) in &self.lines {
            let Some(trace) = self.store.trace(key) else {
                continue;
            };
            let points: Vec<_> = trace
                .iter()
                .map(|p| {
                    p.value.map(|v| {
                        Point::new(
                            5. + x_fraction(p.at, first, last) * w,
                            5. + h * (1. - ((v - bottom) / (top - bottom)).clamp(0., 1.) as f32),
                        )
                    })
                })
                .collect();
            for segment in points.split(Option::is_none) {
                let mut iter = segment.iter().flatten().copied();
                let Some(start) = iter.next() else { continue };
                if segment.len() == 1 {
                    frame.fill(&Path::circle(start, 1.7), color);
                    continue;
                }
                let path = Path::new(|path| {
                    path.move_to(start);
                    trace_lines(start, iter, |point| path.line_to(point));
                });
                frame.stroke(
                    &path,
                    Stroke::default()
                        .with_width(1.8)
                        .with_color(color)
                        .with_line_join(LineJoin::Round)
                        .with_line_cap(LineCap::Round),
                );
            }
            if let Some(Some(tip)) = points.last() {
                frame.fill(&Path::circle(*tip, 4.6), Color { a: 0.18, ..color });
                frame.fill(&Path::circle(*tip, 2.6), color);
            }
        }
        if let Some(pointer) = pointer
            && let Some(trace) = samples().next()
        {
            let x = |at| 5. + x_fraction(at, first, last) * w;
            // Select by time, including failed acquisitions. Never snap a gap
            // to a neighboring value or treat it as a zero.
            if let Some(p) = trace.iter().min_by(|a, b| {
                (x(a.at) - pointer.x)
                    .abs()
                    .total_cmp(&(x(b.at) - pointer.x).abs())
            }) {
                self.inspect(frame, x(p.at), p.at);
            }
        }
    }

    fn inspect(&self, frame: &mut Frame<Renderer>, x: f32, at: Instant) {
        let compact = frame.width() < 160.;
        let width = if compact {
            78.
        } else {
            78. + self.lines.len() as f32 * 60.
        };
        let left = if x < frame.width() / 2. {
            frame.width() - width
        } else {
            0.
        }
        .max(0.);
        let height = if compact { 34. } else { 21. };
        frame.stroke(
            &Path::line(Point::new(x, 1.), Point::new(x, frame.height() - 1.)),
            Stroke::default().with_color(super::MUTED),
        );
        frame.fill_rectangle(
            Point::new(left, 0.),
            Size::new(width, height),
            crate::ui::BACKGROUND,
        );
        let mut label = |content, color, x, y| {
            frame.fill_text(Text {
                content,
                position: Point::new(left + x, y),
                size: 11.into(),
                font: Font::MONOSPACE,
                color,
                ..Default::default()
            })
        };
        label(
            format!("{:.1} s ago", at.elapsed().as_secs_f32()),
            super::MUTED,
            6.,
            3.,
        );
        for (i, &(key, ink)) in self.lines.iter().enumerate() {
            let value = self
                .store
                .trace(key)
                .and_then(|t| t.iter().find(|p| p.at == at))
                .and_then(|p| p.value);
            let value = match (self.scale, value) {
                (_, None) => "Gap".to_owned(),
                (Scale::Load, Some(n)) => format!("{n:.0}%"),
                (Scale::Temperature, Some(n)) => format!("{n:.1} °C"),
                (Scale::Power, Some(n)) => format!("{n:.1} W"),
            };
            let (x, y) = if compact {
                (6., 17.)
            } else {
                (78. + 60. * i as f32, 3.)
            };
            label(value, ink, x, y);
        }
    }
}

impl Widget<Message, Theme, Renderer> for Plot {
    fn size(&self) -> Size<Length> {
        Size::new(Fill, Length::Fixed(self.height))
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Fill, Length::Fixed(self.height))
    }
    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        if matches!(
            event,
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft)
        ) {
            shell.request_redraw();
        }
    }
    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.width <= 10. || bounds.height <= 10. || !bounds.intersects(viewport) {
            return;
        }
        let mut frame = Frame::new(renderer, bounds.size());
        self.paint(
            &mut frame,
            cursor
                .position_in(bounds)
                .filter(|_| cursor.is_over(*viewport)),
        );
        renderer.with_translation(Vector::new(bounds.x, bounds.y), |r| {
            r.draw_geometry(frame.into_geometry())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn trace_strokes_preserve_extrema_timings_and_segment_ends() {
        for (ys, expected) in [
            (&[1., 2.03, 3., 4., 3., 2., 1.][..], &[0, 3, 6][..]),
            (&[3., 3., 3., 3.], &[0, 3]),
            (&[0., 1., 1.5], &[0, 1, 2]),
            (&[0., 0.01, 0., 0.01], &[0, 1, 2, 3]),
        ] {
            let points: Vec<_> = ys
                .iter()
                .enumerate()
                .map(|(i, &y)| Point::new(i as f32, y))
                .collect();
            let mut emitted = vec![0];
            trace_lines(points[0], points[1..].iter().copied(), |p| {
                emitted.push(p.x as usize)
            });
            assert_eq!(emitted, expected);
        }
    }

    #[test]
    fn range_and_time_axes_do_not_depend_on_a_window_or_a_poll_rate() {
        assert_eq!(Scale::Load.limits([21., 35.].into_iter()), (0., 100.));
        assert_eq!(
            Scale::Temperature.limits([24., 74.].into_iter()),
            (20., 80.)
        );
        assert_eq!(Scale::Power.limits([0.].into_iter()), (0., 25.));
        let t = Instant::now();
        assert_eq!(x_fraction(t, t, t), 1.);
        assert_eq!(
            x_fraction(t + Duration::from_secs(1), t, t + Duration::from_secs(4)),
            0.25
        );
    }
}
