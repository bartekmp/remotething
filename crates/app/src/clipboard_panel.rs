//! The side panel of a connection with what was copied inside it.

use std::time::SystemTime;

use iced::keyboard::key::Code;
use iced::widget::{button, column, container, responsive, row, scrollable, space, stack, text};
use iced::{Element, Length};
use remotething_secrets::{Clip, ClipHistory};

use crate::i18n::fl;
use crate::icons;
use crate::side_pane::{self, Edge, Pane};
use crate::theme;

/// The most of a revealed text that is drawn; copy and paste always take all of it.
const PREVIEW_CHARACTERS: usize = 500;

/// How long the server gets to take a pasted text before Ctrl+V is pressed.
pub(crate) const SETTLE: std::time::Duration = std::time::Duration::from_millis(300);

/// What a remote desktop is told to press to paste.
pub(crate) fn paste_keys() -> crate::send_keys::Combo {
    vec![Code::ControlLeft, Code::KeyV]
}

/// The panel of one connection and what it has collected.
#[derive(Default)]
pub struct State {
    pub(crate) open: bool,
    /// Whether the left edge is being dragged.
    pub(crate) resizing: bool,
    /// The one entry shown in the clear.
    revealed: Option<u64>,
    pub(crate) history: ClipHistory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// The button that opens and closes the panel.
    Toggled,
    /// "Show" or "Hide" on an entry.
    RevealPressed(u64),
    CopyPressed(u64),
    PastePressed(u64),
    ClearPressed,
    /// The left edge of the panel is dragged.
    Edge(Edge),
}

/// What the connection has to do with an entry's text.
pub(crate) enum Event {
    /// Put it on this computer's clipboard.
    Copy(String),
    /// Put it into the remote session.
    Paste(String),
}

impl State {
    /// A text was copied inside the connection.
    pub(crate) fn record(&mut self, text: &str) {
        self.history.push(text);
    }

    /// What the button that opens the panel says.
    pub(crate) fn button_label(&self) -> String {
        if self.history.is_empty() {
            fl!("clips-open")
        } else {
            fl!("clips-open-count", count = self.history.len())
        }
    }
}

pub(crate) fn update(state: &mut State, message: Message) -> Option<Event> {
    let text_of = |state: &State, id| state.history.reveal(id).map(|text| text.to_string());
    match message {
        Message::Toggled => {
            state.open = !state.open;
            state.resizing = false;
            state.revealed = None;
        }
        Message::RevealPressed(id) => {
            state.revealed = (state.revealed != Some(id)).then_some(id);
        }
        Message::ClearPressed => {
            state.history.clear();
            state.revealed = None;
        }
        Message::Edge(edge) => side_pane::update(Pane::Clipboard, &mut state.resizing, edge),
        Message::CopyPressed(id) => return text_of(state, id).map(Event::Copy),
        Message::PastePressed(id) => return text_of(state, id).map(Event::Paste),
    }
    None
}

/// `body` with the panel over its right side, while the panel is open.
pub(crate) fn over<'a, M: Clone + 'a>(
    body: Element<'a, M>,
    state: &'a State,
    wrap: fn(Message) -> M,
) -> Element<'a, M> {
    if !state.open {
        return body;
    }
    let side = responsive(move |area| {
        let width = side_pane::width_in(Pane::Clipboard, area.width);
        let panel = panel(state, width).map(wrap);
        side_pane::layer(panel, area.width, state.resizing, move |edge| {
            wrap(Message::Edge(edge))
        })
    });
    stack![body, side].into()
}

fn panel(state: &State, width: f32) -> Element<'_, Message> {
    let header = row![
        text(fl!("clips-title")),
        space().width(Length::Fill),
        small_button(fl!("clips-clear"), Message::ClearPressed),
        button(icons::view(icons::CLOSE, theme::TEXT_SMALL))
            .padding([2, 6])
            .style(theme::entry(false))
            .on_press(Message::Toggled),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);

    let list: Element<'_, Message> = if state.history.is_empty() {
        quiet(fl!("clips-empty"))
    } else {
        let entries = state.history.clips().map(|clip| entry(state, clip));
        scrollable(column(entries).spacing(10).padding(iced::Padding {
            // Room for the scrollbar.
            right: 12.0,
            ..iced::Padding::ZERO
        }))
        .into()
    };

    container(column![header, list].spacing(theme::GAP))
        .width(Length::Fixed(width))
        .height(Length::Fill)
        .padding(theme::PANEL_PADDING)
        .style(theme::floating)
        .into()
}

fn entry(state: &State, clip: Clip) -> Element<'_, Message> {
    let shown = state.revealed == Some(clip.id);
    let preview = match state.history.reveal(clip.id).filter(|_| shown) {
        Some(full) => {
            let start: String = full.chars().take(PREVIEW_CHARACTERS).collect();
            text(start)
                .size(theme::TEXT_SMALL)
                .wrapping(text::Wrapping::Glyph)
        }
        None => text("••••••••").size(theme::TEXT_SMALL),
    };
    let reveal = if shown {
        fl!("clips-hide")
    } else {
        fl!("clips-show")
    };
    column![
        quiet(fl!(
            "clips-entry",
            time = clock(clip.at),
            count = clip.characters
        )),
        preview,
        row![
            small_button(reveal, Message::RevealPressed(clip.id)),
            small_button(fl!("clips-copy"), Message::CopyPressed(clip.id)),
            small_button(fl!("clips-paste"), Message::PastePressed(clip.id)),
        ]
        .spacing(6),
        theme::horizontal_divider(),
    ]
    .spacing(4)
    .into()
}

fn small_button<'a>(label: String, message: Message) -> Element<'a, Message> {
    button(text(label).size(theme::TEXT_SMALL))
        .padding([2, 8])
        .style(theme::pill)
        .on_press(message)
        .into()
}

fn quiet<'a>(words: String) -> Element<'a, Message> {
    text(words)
        .size(theme::TEXT_SMALL)
        .style(theme::secondary_text)
        .into()
}

/// The time of day on this computer.
fn clock(at: SystemTime) -> String {
    jiff::Timestamp::try_from(at).map_or_else(
        |_| String::new(),
        |moment| {
            moment
                .to_zoned_datetime(jiff::tz::TimeZone::system())
                .strftime("%H:%M:%S")
                .to_string()
        },
    )
}

#[cfg(test)]
#[path = "clipboard_panel_tests.rs"]
mod tests;
