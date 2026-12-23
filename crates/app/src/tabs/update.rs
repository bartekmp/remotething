//! Starting the content of a tab, and what each message does.

use iced::Task;
use iced::widget::operation;
use remotething_core::{
    LocalSettings, Protocol, Quality, QuickTarget, ResolvedConnection, parse_quick,
};

use super::{Content, Message, NAME_LIMIT, RENAME_INPUT, SHARE_LIMITS, State, Tab};
use crate::desktop;
use crate::ftp_tab;
use crate::launcher;
use crate::recent::Recent;
use crate::session::{self, Context};
use crate::vnc_tab;

/// The title, content and first task of a tab for a connection.
pub(super) fn start(
    id: u64,
    connection: ResolvedConnection,
    context: &Context<'_>,
    recent: &mut Recent,
) -> (String, Content, Task<Message>) {
    recent.touch(&connection.id);
    start_connection(id, connection, None, context)
}

/// The title, content and first task of a tab for a connection, signing in as
/// `typed_username` when the connection has no credential.
fn start_connection(
    id: u64,
    connection: ResolvedConnection,
    typed_username: Option<String>,
    context: &Context<'_>,
) -> (String, Content, Task<Message>) {
    let title = connection.name.clone();
    match connection.protocol {
        Protocol::Ssh | Protocol::Sftp | Protocol::Wsl | Protocol::Local => {
            let (session, task) = session::State::start_as(connection, typed_username, context);
            let task = task.map(move |message| Message::Session(id, message));
            (title, Content::Session(Box::new(session)), task)
        }
        Protocol::Rdp => {
            let (desktop, task) = desktop::State::start(connection, typed_username, context);
            let task = task.map(move |message| Message::Desktop(id, message));
            (title, Content::Desktop(Box::new(desktop)), task)
        }
        Protocol::Ftp | Protocol::Ftps | Protocol::Smb | Protocol::Nfs => {
            let (ftp, task) = ftp_tab::State::start(connection, typed_username, context);
            let task = task.map(move |message| Message::Ftp(id, message));
            (title, Content::Ftp(Box::new(ftp)), task)
        }
        Protocol::Vnc => {
            let (vnc, task) = vnc_tab::State::start(connection, context);
            let task = task.map(move |message| Message::Vnc(id, message));
            (title, Content::Vnc(Box::new(vnc)), task)
        }
    }
}

/// The title, content and first task of a tab for a typed connection string.
/// Nothing is written to the tree or to the recent list.
pub(super) fn start_quick(
    id: u64,
    target: &QuickTarget,
    context: &Context<'_>,
) -> (String, Content, Task<Message>) {
    let name = if target.protocol == Protocol::Local {
        crate::local_shell::title(&target.host)
    } else {
        target.label()
    };
    let connection = ResolvedConnection {
        terminal_theme: None,
        remote_command: None,
        // Not in the tree, so it has no id yet.
        id: String::new(),
        name,
        protocol: target.protocol,
        host: target.host.clone(),
        port: target.port_or_default(),
        credential: None,
        jump: None,
        forwards: Vec::new(),
        local: LocalSettings::default(),
        desktop_quality: Quality::default(),
        desktop_clipboard: true,
    };
    start_connection(id, connection, target.username.clone(), context)
}

pub fn update(
    state: &mut State,
    message: Message,
    context: &mut Context<'_>,
    recent: &mut Recent,
) -> Task<Message> {
    match message {
        // The window takes these before they get here.
        Message::Page(_) => {}
        Message::TabPressed(index) => {
            if let Some(tab) = state.tabs.get(index) {
                let id = tab.id;
                state.set_active(index);
                state.dragged = Some(id);
                // A pressed tab is under the pointer, whatever was reported before.
                state.hovered = Some(index);
            }
        }
        Message::TabEntered(index) => state.hovered = Some(index),
        Message::TabExited(index) => {
            // Entering the next tab can be reported before leaving this one.
            if state.hovered == Some(index) {
                state.hovered = None;
            }
        }
        Message::CloseRequested(index) => state.request_close(index),
        Message::CloseConfirmed => state.confirm_close(),
        Message::CloseCancelled => state.confirming_close = None,
        Message::NewTabPressed => return state.open_launcher(),
        Message::OverflowToggled => state.overflow_open = !state.overflow_open,
        Message::OverflowPicked(index) => {
            state.overflow_open = false;
            state.set_active(index);
        }
        Message::MenuRequested(index) => {
            state.dragged = None;
            state.menu = state.tabs.get(index).map(|tab| tab.id);
        }
        Message::MenuDismissed => state.menu = None,
        Message::MenuSavePressed => {
            let tab = state.menu.take().and_then(|id| state.index_of(id));
            if let Some(tab) = tab.map(|index| &state.tabs[index])
                && let Some(target) = &tab.unsaved
            {
                state.save_request = Some((tab.id, target.clone()));
            }
        }
        Message::MenuClosePressed => {
            if let Some(index) = state.menu.take().and_then(|id| state.index_of(id)) {
                state.request_close(index);
            }
        }
        Message::MenuSplitPressed => {
            // The tab of the menu goes beside the front one, unless it is the front one.
            let beside = state
                .menu
                .take()
                .filter(|id| state.index_of(*id) != Some(state.active));
            if beside.is_some() {
                state.split = beside;
            }
        }
        Message::MenuMovePressed => {
            let tab = state.menu.take().and_then(|id| state.index_of(id));
            state.move_request = tab
                .map(|index| &state.tabs[index])
                .filter(|tab| State::can_move(tab))
                .map(|tab| tab.id);
        }
        Message::MenuRenamePressed => {
            let tab = state.menu.take().and_then(|id| state.index_of(id));
            if let Some(tab) = tab.map(|index| &state.tabs[index]) {
                state.renaming = Some((tab.id, tab.title.clone()));
                return operation::focus(RENAME_INPUT).chain(operation::select_all(RENAME_INPUT));
            }
        }
        Message::RenameTyped(typed) => {
            if let Some((_, name)) = &mut state.renaming {
                *name = typed.chars().take(NAME_LIMIT).collect();
            }
        }
        Message::RenameSubmitted => {
            if let Some((id, name)) = state.renaming.take() {
                let name = name.trim();
                if let Some(tab) = state.tabs.iter_mut().find(|tab| tab.id == id)
                    && !name.is_empty()
                {
                    tab.title = name.to_string();
                }
            }
        }
        Message::RenameCancelled => state.renaming = None,
        Message::MenuUnsplitPressed => {
            state.menu = None;
            state.split = None;
            state.resizing = false;
        }
        Message::MenuRotatePressed => {
            state.menu = None;
            state.split_stacked = !state.split_stacked;
        }
        Message::DividerReset => {
            state.resizing = false;
            state.split_share = None;
        }
        Message::DividerPressed => state.resizing = state.split.is_some(),
        Message::DividerMoved(share) => {
            if state.resizing && share.is_finite() {
                state.split_share = Some(share.clamp(SHARE_LIMITS.0, SHARE_LIMITS.1));
            }
        }
        Message::PaneFocused(id) => state.activate_id(id),
        Message::Launcher(id, message) => {
            return update_launcher(state, id, message, context, recent);
        }
        Message::Desktop(id, message) => {
            let desktop = state.tabs.iter_mut().find(|tab| tab.id == id);
            if let Some(Tab {
                content: Content::Desktop(desktop),
                ..
            }) = desktop
            {
                return desktop::update(desktop, message, context)
                    .map(move |message| Message::Desktop(id, message));
            }
        }
        Message::Ftp(id, message) => {
            let ftp = state.tabs.iter_mut().find(|tab| tab.id == id);
            if let Some(Tab {
                content: Content::Ftp(ftp),
                ..
            }) = ftp
            {
                return ftp_tab::update(ftp, message, context)
                    .map(move |message| Message::Ftp(id, message));
            }
        }
        Message::Vnc(id, message) => {
            let vnc = state.tabs.iter_mut().find(|tab| tab.id == id);
            if let Some(Tab {
                content: Content::Vnc(vnc),
                ..
            }) = vnc
            {
                return vnc_tab::update(vnc, message, context)
                    .map(move |message| Message::Vnc(id, message));
            }
        }
        Message::Session(id, message) => {
            // The tab may have been closed while the result was on its way.
            let session = state.tabs.iter_mut().find(|tab| tab.id == id);
            if let Some(Tab {
                content: Content::Session(session),
                ..
            }) = session
            {
                return session::update(session, message, context)
                    .map(move |message| Message::Session(id, message));
            }
        }
    }
    Task::none()
}

fn update_launcher(
    state: &mut State,
    id: u64,
    message: launcher::Message,
    context: &Context<'_>,
    recent: &mut Recent,
) -> Task<Message> {
    let Some(tab) = state.tabs.iter_mut().find(|tab| tab.id == id) else {
        return Task::none();
    };
    let Content::Launcher(query) = &mut tab.content else {
        return Task::none();
    };

    // A typed connection string wins over the search results.
    let quick = match &message {
        launcher::Message::QuickPicked(target) => Some(target.clone()),
        launcher::Message::Submitted => parse_quick(query),
        _ => None,
    };
    if let Some(target) = quick {
        let (title, content, task) = start_quick(id, &target, context);
        tab.title = title;
        tab.content = content;
        tab.unsaved = Some(target);
        return task;
    }

    let picked = match message {
        launcher::Message::QueryChanged(typed) => {
            *query = typed;
            return Task::none();
        }
        launcher::Message::Picked(connection_id) => Some(connection_id),
        launcher::Message::Submitted => launcher::entries(context.store, recent.ids(), query)
            .first()
            .map(|connection| connection.id.clone()),
        launcher::Message::QuickPicked(_) => None,
    };
    let Some(connection) = picked.and_then(|id| context.store.resolve(&id).ok()) else {
        return Task::none();
    };

    // The connection takes over the tab it was picked in.
    let (title, content, task) = start(id, connection, context, recent);
    tab.title = title;
    tab.content = content;
    task
}
