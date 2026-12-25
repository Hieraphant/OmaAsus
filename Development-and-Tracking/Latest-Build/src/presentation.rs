//! Pace the presentation stream, never the telemetry worker. Only one redraw
//! notification can be queued or awaiting paint. A slow pair skips intermediate
//! samples together while the feed keeps collecting history at the requested Hz.
use crate::{Message, Surface};
use iced::{
    Element, Fill, Length, Rectangle, Renderer, Size, Theme,
    advanced::{Layout, Widget, layout, mouse, renderer, widget::Tree},
    widget::stack,
};
use std::time::Duration;
use tokio::{sync::watch, time::timeout};

const MAIN: u8 = 1;
const QUICK: u8 = 2;
const PAINT_TIMEOUT: Duration = Duration::from_secs(1);

#[derive(Default)]
struct Frame {
    queued: bool,
    sample: u64,
    waiting: u8,
    // Wayland can stop sending frames without reporting minimization.
    dormant: u8,
}

/// One sender shared between the watch task and both window trees. Each
/// transition is atomic with respect to the others, including the timeout.
#[derive(Clone)]
pub(crate) struct Presentation(watch::Sender<Frame>);

impl Default for Presentation {
    fn default() -> Self {
        Self(watch::Sender::new(Frame::default()))
    }
}

impl Presentation {
    /// Called by the single stream immediately before yielding Redraw. A
    /// delayed GUI update must not allow another redraw to enter its queue.
    pub fn reserve(&self) {
        self.0.send_modify(|frame| frame.queued = true);
    }

    /// Called once by that update when it pins the newest snapshot.
    pub fn expect(&self, sample: u64, main: bool, quick: bool) {
        let visible = (u8::from(main) * MAIN) | (u8::from(quick) * QUICK);
        self.0.send_modify(|frame| {
            frame.queued = false;
            frame.sample = sample;
            frame.dormant &= visible;
            frame.waiting = visible & !frame.dormant;
        });
    }

    /// Wait before taking the next publication from the coalescing watch.
    /// The paint deadline starts only after the GUI has received the message.
    /// Return the actual sample pinned by the GUI. It can be newer than the
    /// watch sample that triggered the redraw if the event queue was busy.
    pub async fn wait(&self) -> u64 {
        let mut rx = self.0.subscribe();
        let _ = rx.wait_for(|frame| !frame.queued).await;
        if timeout(PAINT_TIMEOUT, rx.wait_for(|frame| frame.waiting == 0))
            .await
            .is_err()
        {
            // One occluded surface must not permanently throttle its sibling.
            // Its next actual paint re-enables pairing automatically.
            self.0.send_modify(Frame::expire);
        }
        self.0.borrow().sample
    }

    pub fn wrap<'a>(
        &self,
        surface: Surface,
        sample: u64,
        element: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let bit = match surface {
            Surface::Main => MAIN,
            Surface::Quick => QUICK,
        };
        let stamp = Element::new(Stamp {
            gate: self.clone(),
            bit,
            sample,
        });
        stack![element, stamp].into()
    }
}

impl Frame {
    fn expire(&mut self) {
        self.dormant |= self.waiting;
        self.waiting = 0;
    }

    fn painted(&mut self, bit: u8, sample: u64) -> bool {
        let resumed = self.dormant & bit != 0;
        self.dormant &= !bit;
        if self.queued || self.sample != sample || self.waiting & bit == 0 {
            return resumed;
        }
        self.waiting &= !bit;
        true
    }
}

/// A transparent, input-inert last layer. The page lays out the stack, then
/// Iced calls this after drawing the page. Compositor presentation is
/// measured separately outside the application.
struct Stamp {
    gate: Presentation,
    bit: u8,
    sample: u64,
}

impl Widget<Message, Theme, Renderer> for Stamp {
    fn size(&self) -> Size<Length> {
        Size::new(Fill, Fill)
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _: &Tree,
        _: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        self.gate
            .0
            .send_if_modified(|f| f.painted(self.bit, self.sample));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::{
        Event, Font,
        advanced::{Shell, clipboard},
        futures::poll,
        widget::button,
    };

    #[tokio::test(flavor = "current_thread")]
    async fn waits_for_the_pinned_pair_in_either_order_and_skips_hidden_windows() {
        let gate = Presentation::default();
        for (first, last) in [(MAIN, QUICK), (QUICK, MAIN)] {
            gate.reserve();
            let pending = gate.wait();
            tokio::pin!(pending);
            assert!(poll!(&mut pending).is_pending());
            gate.expect(41, true, true);
            for (bit, sample) in [(first, 41), (first, 41), (last, 40)] {
                gate.0.send_if_modified(|f| f.painted(bit, sample));
                assert!(poll!(&mut pending).is_pending());
            }
            gate.0.send_if_modified(|f| f.painted(last, 41));
            assert_eq!(poll!(&mut pending), std::task::Poll::Ready(41));
        }
        gate.reserve();
        gate.expect(52, false, false);
        assert_eq!(poll!(Box::pin(gate.wait())), std::task::Poll::Ready(52));
    }

    #[test]
    fn an_unresponsive_window_waits_again_after_its_first_paint() {
        let gate = Presentation::default();
        gate.expect(5, true, true);
        gate.0.send_if_modified(|f| f.painted(MAIN, 5));
        gate.0.send_modify(Frame::expire);
        gate.expect(6, true, true);
        assert_eq!(gate.0.borrow().waiting, MAIN);
        gate.0.send_if_modified(|f| f.painted(QUICK, 6));
        assert_eq!(gate.0.borrow().waiting, MAIN);
        gate.expect(7, true, true);
        assert_eq!(gate.0.borrow().waiting, MAIN | QUICK);
    }

    #[test]
    fn layout_and_clicks_do_not_acknowledge_a_sample_but_drawing_does() {
        let gate = Presentation::default();
        gate.expect(18, false, true);
        let mut tile = gate.wrap(
            Surface::Quick,
            18,
            button("Open").on_press(Message::ShowMain).into(),
        );
        let mut renderer = Renderer::new(Font::DEFAULT, iced::Pixels(16.));
        let mut tree = Tree::empty();
        tree.diff(tile.as_widget());
        let widget = tile.as_widget_mut();
        let limits = layout::Limits::new(Size::ZERO, Size::new(300., 100.));
        let node = widget.layout(&mut tree, &renderer, &limits);
        let cursor = mouse::Cursor::Available(node.bounds().center());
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
        assert_eq!(messages, [Message::ShowMain]);
        assert_eq!(gate.0.borrow().waiting, QUICK);
        widget.draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style::default(),
            Layout::new(&node),
            cursor,
            &node.bounds(),
        );
        assert_eq!(gate.0.borrow().waiting, 0);
    }
}
