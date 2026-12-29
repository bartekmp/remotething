//! The panes at the right of a session, files and copied texts: how wide they are, and
//! the left edge that is dragged to change it.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use iced::widget::{container, mouse_area, opaque, row, space, stack};
use iced::{Element, Length, mouse::Interaction};

use crate::theme;

const MIN_WIDTH: f32 = 240.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pane {
    Files,
    Clipboard,
}

/// How wide each pane is wanted, in pixels. All sessions share it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Widths {
    pub(crate) files: u16,
    pub(crate) clipboard: u16,
}

static WIDTHS: Mutex<Widths> = Mutex::new(Widths {
    files: 320,
    clipboard: 320,
});
/// Set when a drag ended and the settings file has not heard of it yet.
static CHANGED: AtomicBool = AtomicBool::new(false);

impl Widths {
    pub(crate) fn current() -> Self {
        *WIDTHS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn set(self) {
        *WIDTHS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = self;
    }

    /// True once after an edge was dragged, for the settings to be saved.
    pub(crate) fn take_changed() -> bool {
        CHANGED.swap(false, Ordering::Relaxed)
    }
}

/// What happens to the left edge of a pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Pressed,
    /// Dragged to where the pane is this wide.
    MovedTo(u16),
}

/// Does what `edge` says; `resizing` is whether the edge of this pane is being dragged.
pub(crate) fn update(pane: Pane, resizing: &mut bool, edge: Edge) {
    match edge {
        Edge::Pressed => *resizing = true,
        Edge::MovedTo(width) if *resizing => {
            let mut widths = Widths::current();
            match pane {
                Pane::Files => widths.files = width,
                Pane::Clipboard => widths.clipboard = width,
            }
            widths.set();
        }
        Edge::MovedTo(_) => {}
    }
}

/// The mouse button went up, anywhere in the window: ends a drag.
pub(crate) fn release(resizing: &mut bool) {
    if std::mem::take(resizing) {
        CHANGED.store(true, Ordering::Relaxed);
    }
}

/// How wide `pane` is drawn in an area `room` wide.
pub(crate) fn width_in(pane: Pane, room: f32) -> f32 {
    let widths = Widths::current();
    let wanted = match pane {
        Pane::Files => widths.files,
        Pane::Clipboard => widths.clipboard,
    };
    limited(f32::from(wanted), room)
}

/// At least the least width, but never more than half of the area.
fn limited(width: f32, room: f32) -> f32 {
    width.max(MIN_WIDTH).min(room / 2.0)
}

/// `content` with its edge at the right of an area `room` wide, as a layer over the rest.
/// `resizing` is whether the edge is being dragged.
pub(crate) fn layer<'a, Message: Clone + 'a>(
    content: Element<'a, Message>,
    room: f32,
    resizing: bool,
    wrap: impl Fn(Edge) -> Message + 'a,
) -> Element<'a, Message> {
    let side = container(row![edge(&wrap), opaque(content)])
        .align_right(Length::Fill)
        .height(Length::Fill);
    if resizing {
        stack![side, drag_cover(room, wrap)].into()
    } else {
        side.into()
    }
}

/// The strip at the left of a pane that is grabbed.
fn edge<'a, Message: Clone + 'a>(wrap: impl Fn(Edge) -> Message) -> Element<'a, Message> {
    let strip = container(space::horizontal())
        .width(Length::Fixed(theme::GAP))
        .height(Length::Fill);
    opaque(
        mouse_area(strip)
            .interaction(Interaction::ResizingHorizontally)
            .on_press(wrap(Edge::Pressed)),
    )
}

/// Lies over the whole area, `room` wide, during a drag and reports where the pointer is.
/// Nothing below it sees the pointer meanwhile.
fn drag_cover<'a, Message: Clone + 'a>(
    room: f32,
    wrap: impl Fn(Edge) -> Message + 'a,
) -> Element<'a, Message> {
    opaque(
        mouse_area(space().width(Length::Fill).height(Length::Fill))
            .interaction(Interaction::ResizingHorizontally)
            .on_move(move |point| wrap(Edge::MovedTo(width_at(point.x, room)))),
    )
}

/// How wide the pane is when its edge is held at `x`.
fn width_at(x: f32, room: f32) -> u16 {
    limited(room - x - theme::GAP / 2.0, room).round() as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pane_stays_between_its_least_width_and_half_of_the_area() {
        let half_gap = theme::GAP / 2.0;

        assert_eq!(width_at(600.0 - half_gap, 1000.0), 400);
        assert_eq!(width_at(100.0, 1000.0), 500);
        assert_eq!(width_at(990.0, 1000.0), 240);
        // In a small window half of the area wins.
        assert_eq!(width_at(390.0, 400.0), 200);
    }

    #[test]
    fn dragging_one_pane_leaves_the_other_and_is_saved_once_after_the_release() {
        let start = Widths {
            files: 320,
            clipboard: 300,
        };
        start.set();
        let mut resizing = false;

        update(Pane::Files, &mut resizing, Edge::MovedTo(400));
        assert_eq!(Widths::current(), start, "the edge is not held");

        update(Pane::Files, &mut resizing, Edge::Pressed);
        update(Pane::Files, &mut resizing, Edge::MovedTo(400));
        assert_eq!(width_in(Pane::Files, 1000.0), 400.0);
        assert_eq!(width_in(Pane::Files, 600.0), 300.0, "a smaller window");
        assert_eq!(width_in(Pane::Clipboard, 1000.0), 300.0);
        assert!(!Widths::take_changed());

        release(&mut resizing);
        assert!(!resizing);
        assert!(Widths::take_changed());
        assert!(!Widths::take_changed());
    }
}
