//! How an SSH session looks in each of its stages.

use iced::widget::{
    Container, button, column, container, opaque, responsive, row, space, stack, text,
};
use iced::{Element, Font, Length};

use crate::challenge;
use crate::clipboard_panel;
use crate::credentials::Hidden;
use crate::files_pane;
use crate::files_view;
use crate::host_key_view;
use crate::i18n::fl;
use crate::paste;
use crate::search;
use crate::session::{Form, Live, Message, Stage, State};
use crate::session_strip;
use crate::side_pane::{self, Pane};
use crate::status_bar;
use crate::terminal_view::{self, Palette};
use crate::theme;

const FORM_WIDTH: f32 = 360.0;

pub fn view<'a>(
    state: &'a State,
    themes: &crate::terminal_settings::State,
) -> Element<'a, Message> {
    let host = state.connection.host.as_str();
    match &state.stage {
        Stage::LoadingSecret | Stage::Connecting => {
            centred(text(fl!("session-connecting", host = host)).style(theme::secondary_text))
        }
        Stage::Asking(form) => centred(sign_in_form(state, form)),
        Stage::Questions(form) => centred(challenge::view(&state.connection.name, form)),
        // The key may belong to a jump host on the way, so its own host is shown.
        Stage::HostKey { key, changed } => centred(host_key_view::question(
            key,
            *changed,
            Message::TrustPressed,
        )),
        Stage::Connected(live) => {
            // A theme chosen for this connection; without one, the terminal follows the app's.
            let palette = state
                .connection
                .terminal_theme
                .as_deref()
                .and_then(|name| themes.library.get(name))
                .map(crate::terminal_theme::Theme::palette);
            let body: Element<'_, Message> = match &live.files {
                // The terminal stays alive behind it; only its view is left out.
                Some(pane) if pane.zoomed => files_box(files_view::view(pane), Length::Fill).into(),
                // The pane takes its own space beside the terminal; it does not cover it.
                Some(pane) => responsive(move |area| {
                    let width = side_pane::width_in(Pane::Files, area.width);
                    let files = files_view::view_beside(pane, width);
                    // A layer above the terminal, whose text may reach under it during a drag.
                    // The box lets it shine through, so the colour of the tab goes behind it.
                    let files = container(files_box(files, Length::Fixed(width)))
                        .style(|theme| container::Style {
                            background: theme::panel(theme).background,
                            ..container::Style::default()
                        })
                        .into();
                    let room_for_pane = space().width(Length::Fixed(width + theme::GAP));
                    stack![
                        row![terminal_with_toolbar(state, live, palette), room_for_pane],
                        side_pane::layer(files, area.width, pane.resizing, |edge| {
                            Message::Files(files_pane::Message::Edge(edge))
                        }),
                    ]
                    .into()
                })
                .into(),
                None => terminal_with_toolbar(state, live, palette),
            };
            let mut layers = column![].spacing(6);
            if let Some(bar) = live.forwards.view() {
                layers = layers.push(bar);
            }
            if let Some(open) = &live.search {
                layers = layers.push(search::view(open, live.screen.found.len()));
            }
            let content = layers.push(body).into();
            status_bar::view(
                content,
                session_strip::bar(state, live),
                Message::DetailsToggled,
            )
        }
        Stage::Browsing(browser) => {
            let summary = if state.username.is_empty() {
                format!("{}:{}", state.connection.host, state.connection.port)
            } else {
                format!(
                    "{}@{}:{}",
                    state.username, state.connection.host, state.connection.port
                )
            };
            let pane = container(files_view::view(&browser.files).map(Message::Files))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(theme::GAP)
                .style(theme::chip);
            column![
                pane,
                text(summary)
                    .size(theme::TEXT_SMALL)
                    .style(theme::secondary_text)
            ]
            .spacing(6)
            .into()
        }
        Stage::Ended(reason) => {
            let reconnect = button(text(fl!("session-reconnect")))
                .style(theme::primary)
                .on_press(Message::ReconnectPressed);
            centred(
                column![text(reason.as_str()), reconnect]
                    .spacing(theme::GAP)
                    .max_width(FORM_WIDTH),
            )
        }
    }
}

/// The terminal with the buttons above it, and what lies over it.
fn terminal_with_toolbar<'a>(
    state: &'a State,
    live: &'a Live,
    palette: Option<Palette>,
) -> Element<'a, Message> {
    let resizing = live.files.as_ref().is_some_and(|pane| pane.resizing);
    let terminal = terminal_view::view(
        &live.screen,
        &live.cache,
        Message::Terminal,
        palette,
        resizing,
    );
    let terminal = match &live.pending_paste {
        Some(pending) => stack![terminal, paste_question(pending)].into(),
        None => terminal,
    };
    // Search, and browsing the server's files when there is a server to browse.
    let mut buttons = row![].spacing(6);
    let search_button = button(text(fl!("search-open")).size(theme::TEXT_SMALL))
        .style(theme::pill)
        .on_press(Message::SearchPressed);
    buttons = buttons.push(search_button);
    let clips_button = button(text(state.clips.button_label()).size(theme::TEXT_SMALL))
        .style(theme::pill)
        .on_press(Message::Clips(clipboard_panel::Message::Toggled));
    buttons = buttons.push(clips_button);
    if live.files.is_none() && live.connection.is_some() {
        let browse = button(text(fl!("files-browse")).size(theme::TEXT_SMALL))
            .style(theme::pill)
            .on_press(Message::BrowseFilesPressed);
        buttons = buttons.push(browse);
    }
    // Over the terminal only, so the buttons above it stay in reach.
    let terminal = clipboard_panel::over(terminal, &state.clips, Message::Clips);
    let toolbar = container(buttons).align_right(Length::Fill);
    column![toolbar, terminal].spacing(6).into()
}

fn files_box(files: Element<'_, files_pane::Message>, width: Length) -> Container<'_, Message> {
    container(files.map(Message::Files))
        .width(width)
        .height(Length::Fill)
        .padding(theme::GAP)
        .style(theme::chip)
}

/// Asks before a long or multi-line paste goes to the shell. It covers the terminal.
fn paste_question(pending: &str) -> Element<'_, Message> {
    let size = fl!(
        "paste-size",
        lines = paste::line_count(pending),
        characters = pending.chars().count()
    );
    let preview = container(
        text(paste::preview(pending))
            .font(Font::MONOSPACE)
            .size(theme::TEXT_SMALL)
            .wrapping(text::Wrapping::Glyph),
    )
    .width(Length::Fill)
    .padding(8)
    .style(theme::chip);
    let buttons = row![
        button(text(fl!("paste-yes")))
            .style(theme::primary)
            .on_press(Message::PasteConfirmed),
        button(text(fl!("paste-no")))
            .style(theme::pill)
            .on_press(Message::PasteCancelled),
    ]
    .spacing(8);
    let question = column![
        text(fl!("paste-question")).size(theme::TEXT_TITLE),
        text(size).style(theme::secondary_text),
        preview,
        text(fl!("paste-explain"))
            .size(theme::TEXT_SMALL)
            .style(theme::secondary_text),
        buttons,
    ]
    .spacing(theme::GAP);
    let dialog = container(question)
        .max_width(FORM_WIDTH + 120.0)
        .padding(theme::PANEL_PADDING)
        .style(theme::floating);
    opaque(container(dialog).center(Length::Fill))
}

fn centred<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content).center(Length::Fill).into()
}

fn sign_in_form<'a>(state: &State, form: &'a Form) -> Element<'a, Message> {
    let mut fields = column![text(state.connection.name.clone()).size(theme::TEXT_TITLE)]
        .spacing(10)
        .max_width(FORM_WIDTH);
    if let Some(jump) = &form.jump {
        fields = fields.push(
            text(fl!("session-jump-password", name = jump.as_str())).style(theme::secondary_text),
        );
    }
    if let Some(note) = &form.note {
        fields = fields.push(text(note.as_str()).style(text::danger));
    }
    if form.ask_username {
        fields = fields.push(
            theme::input(&fl!("session-username"), &form.username)
                .on_input(Message::UsernameChanged)
                .on_submit(Message::Submitted),
        );
    }
    let secret_label = if form.jump.is_none() && state.asks_for_passphrase() {
        fl!("session-passphrase")
    } else {
        fl!("session-password")
    };
    fields = fields.push(
        theme::input(&secret_label, &form.secret)
            .secure(true)
            .on_input(|typed| Message::SecretChanged(Hidden(typed)))
            .on_submit(Message::Submitted),
    );
    fields
        .push(
            button(text(fl!("session-connect")))
                .style(theme::primary)
                .on_press(Message::Submitted),
        )
        .into()
}
