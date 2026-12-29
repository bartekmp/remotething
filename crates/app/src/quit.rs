//! Closing the main window ends the app, so it asks first when that would cut a connection.

use iced::keyboard::{Key, key::Named};
use iced::widget::{button, column, container, opaque, row, text};
use iced::{Element, Length, Task, window};

use crate::app::{self, State};
use crate::i18n::fl;
use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    Confirmed,
    Cancelled,
}

impl State {
    /// How many connections are active, in every window.
    fn live_connections(&self) -> usize {
        let detached: usize = self
            .detached
            .iter()
            .map(|window| window.tabs.live_count())
            .sum();
        self.tabs.live_count() + detached
    }
}

/// The user wants to close a window. Only the main one waits for an answer: a window of its
/// own closes by itself and gives its tabs back.
pub(crate) fn on_close_requested(state: &mut State, window: window::Id) -> Task<app::Message> {
    if state.main_window != Some(window) {
        return Task::none();
    }
    if state.live_connections() == 0 {
        return window::close(window);
    }
    state.confirming_quit = true;
    // The request can come from the taskbar, with the window minimized or behind others.
    Task::batch([window::minimize(window, false), window::gain_focus(window)])
}

pub(crate) fn on_answer(state: &mut State, answer: Message) -> Task<app::Message> {
    state.confirming_quit = false;
    match (answer, state.main_window) {
        (Message::Confirmed, Some(window)) => window::close(window),
        _ => Task::none(),
    }
}

/// The keys of the main window while the question is open: nothing reaches what is behind it.
pub(crate) fn on_key(state: &mut State, key: &Key) -> Task<app::Message> {
    match key {
        Key::Named(Named::Enter) => on_answer(state, Message::Confirmed),
        Key::Named(Named::Escape) => on_answer(state, Message::Cancelled),
        _ => Task::none(),
    }
}

/// Covers the window so nothing else can be clicked while the question is open.
pub(crate) fn view(state: &State) -> Element<'_, Message> {
    let buttons = row![
        button(text(fl!("quit-yes")))
            .style(theme::danger)
            .on_press(Message::Confirmed),
        button(text(fl!("quit-no")))
            .style(theme::pill)
            .on_press(Message::Cancelled),
    ]
    .spacing(8);
    let question = column![
        text(fl!("quit-question")).size(theme::TEXT_TITLE),
        text(fl!("quit-explain", count = state.live_connections())).style(theme::secondary_text),
        buttons,
    ]
    .spacing(theme::GAP);
    let dialog = container(question)
        .max_width(380.0)
        .padding(theme::PANEL_PADDING)
        .style(theme::floating);
    opaque(container(dialog).center(Length::Fill))
}

#[cfg(test)]
#[path = "quit_tests.rs"]
mod tests;
