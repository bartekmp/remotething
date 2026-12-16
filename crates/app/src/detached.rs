//! Tabs in windows of their own, to put a session on each screen.
//!
//! A window of its own has a `tabs::State` just like the main one. While a message of that
//! window is handled, its tabs are swapped in as the app's tabs, so keys, the clipboard and
//! everything else work the way they do in the main window.

use iced::{Element, Point, Size, Task, window};

use crate::app::{Message, State};
use crate::session;
use crate::tabs;
use crate::tabs_view;
use crate::theme as look;

/// A window that holds tabs moved out of the main one.
pub(crate) struct Window {
    pub(crate) id: window::Id,
    pub(crate) tabs: tabs::State,
    /// Where the pointer is in this window, and how big the window is: a tab carried out of
    /// it can be told from one that is only being moved inside.
    pub(crate) pointer: Point,
    pub(crate) size: Size,
}

/// The size of a new window of its own.
const SIZE: Size = Size::new(900.0, 650.0);

impl State {
    /// The tabs of the window, whether it is the main one or one of its own.
    pub(crate) fn tabs_of(&self, id: window::Id) -> &tabs::State {
        self.detached
            .iter()
            .find(|window| window.id == id)
            .map_or(&self.tabs, |window| &window.tabs)
    }

    /// Whether a remote desktop in any window wants the local clipboard.
    pub(crate) fn any_desktop_has_keys(&self) -> bool {
        self.desktop_has_keys()
            || self
                .detached
                .iter()
                .any(|window| self.desktop_has_keys_in(&window.tabs))
    }

    /// Whether a recording runs in any window.
    pub(crate) fn any_window_recording(&self) -> bool {
        self.tabs.any_recording()
            || self
                .detached
                .iter()
                .any(|window| window.tabs.any_recording())
    }
}

/// What a window of its own shows: its tabs, filling the window.
pub(crate) fn view(state: &State, id: window::Id) -> Element<'_, Message> {
    let tabs = state.tabs_of(id);
    let content = tabs_view::view(
        tabs,
        &state.store,
        &state.recent,
        state.preferences.tab_layout,
        state.now,
        state,
    )
    .map(move |message| Message::Detached(id, message));
    iced::widget::container(
        iced::widget::container(content)
            .width(iced::Length::Fill)
            .height(iced::Length::Fill)
            .padding(look::PANEL_PADDING)
            .style(look::panel),
    )
    .padding(look::GAP)
    .into()
}

/// The title of a window of its own: the tab in front.
pub(crate) fn title(state: &State, id: window::Id) -> Option<String> {
    let window = state.detached.iter().find(|window| window.id == id)?;
    let tab = window.tabs.tabs.get(window.tabs.active)?;
    Some(tab.title.clone())
}

/// Runs `work` as if the tabs of `window` were the app's own.
pub(crate) fn in_window(
    state: &mut State,
    window: window::Id,
    work: impl FnOnce(&mut State) -> Task<Message>,
) -> Task<Message> {
    let Some(index) = state.detached.iter().position(|entry| entry.id == window) else {
        return work(state);
    };
    std::mem::swap(&mut state.tabs, &mut state.detached[index].tabs);
    let task = work(state);
    std::mem::swap(&mut state.tabs, &mut state.detached[index].tabs);

    // Tabs sent back to the main window arrive here, once the main tabs are back in place.
    for tab in std::mem::take(&mut state.returning) {
        state.tabs.adopt(tab);
    }
    if state.detached[index].tabs.tabs.is_empty() {
        state.detached.remove(index);
        return Task::batch([task, window::close(window)]);
    }
    task
}

/// Runs `work` in the window that has the keyboard.
pub(crate) fn in_focused(
    state: &mut State,
    work: impl FnOnce(&mut State) -> Task<Message>,
) -> Task<Message> {
    match state.focused {
        Some(window) => in_window(state, window, work),
        None => work(state),
    }
}

/// An event of a window: what is tied to the window goes to its tabs.
pub(crate) fn on_window_message(
    state: &mut State,
    window: window::Id,
    message: Message,
) -> Task<Message> {
    let is_detached = state.detached.iter().any(|entry| entry.id == window);
    match message {
        Message::WindowFocused => {
            state.focused = Some(window);
            Task::none()
        }
        // The size and place of the main window is what is remembered.
        Message::WindowResized(size) if is_detached => {
            set_window(state, window, |entry| entry.size = size);
            Task::none()
        }
        Message::PointerMoved(position) if is_detached => {
            set_window(state, window, |entry| entry.pointer = position);
            Task::none()
        }
        Message::WindowMaximized(_) if is_detached => Task::none(),
        // Everything below is about one window's tabs.
        Message::KeyPressed { .. } | Message::KeyReleased { .. } | Message::FileDropped(_) => {
            in_window(state, window, |state| crate::app::update(state, message))
        }
        other => crate::app::update(state, other),
    }
}

fn set_window(state: &mut State, id: window::Id, change: impl FnOnce(&mut Window)) {
    if let Some(entry) = state.detached.iter_mut().find(|entry| entry.id == id) {
        change(entry);
    }
}

/// A tab carried in a window of its own, if the mouse button goes up with the pointer outside
/// that window and over the main one: it goes back. Asks where both windows are.
pub(crate) fn dropped_on_main(state: &State) -> Task<Message> {
    let Some(main) = state.main_window else {
        return Task::none();
    };
    let main_size = state.window;
    let tasks = state.detached.iter().filter_map(|entry| {
        let id = entry.tabs.dragged?;
        let carried = entry.tabs.index_of(id)?;
        let outside = entry.pointer.x < 0.0
            || entry.pointer.y < 0.0
            || entry.pointer.x > entry.size.width
            || entry.pointer.y > entry.size.height;
        if !outside || !tabs::State::can_move(&entry.tabs.tabs[carried]) {
            return None;
        }
        let (window, pointer) = (entry.id, entry.pointer);
        Some(
            window::position(window)
                .and_then(move |own| {
                    window::position(main).map(move |origin| origin.map(|origin| (own, origin)))
                })
                .map(move |places| {
                    let over_main = places.is_some_and(|(own, origin)| {
                        let x = own.x + pointer.x - origin.x;
                        let y = own.y + pointer.y - origin.y;
                        x >= 0.0 && y >= 0.0 && x <= main_size.width && y <= main_size.height
                    });
                    Message::DroppedOnMain(window, id, over_main)
                }),
        )
    });
    Task::batch(tasks)
}

/// A tab let go over the main window: back it goes, and its window closes if it was the last.
pub(crate) fn move_back(
    state: &mut State,
    window: window::Id,
    tab: u64,
    over_main: bool,
) -> Task<Message> {
    if !over_main {
        return Task::none();
    }
    in_window(state, window, |state| {
        if let Some(tab) = state.tabs.take_tab(tab) {
            state.returning.push(tab);
        }
        Task::none()
    })
}

/// A message about a tab. Answers of background work come back by tab id, so they are
/// handed to the window where the tab is now.
pub(crate) fn route_tabs_message(state: &mut State, message: tabs::Message) -> Task<Message> {
    let owner = message.tab_id().and_then(|id| {
        state
            .detached
            .iter()
            .find(|window| window.tabs.has_tab(id))
            .map(|window| window.id)
    });
    match owner {
        Some(window) => on_tabs_message(state, window, message),
        None => handle_tabs_message(state, message),
    }
}

/// A message from the tabs of a window of its own.
pub(crate) fn on_tabs_message(
    state: &mut State,
    window: window::Id,
    message: tabs::Message,
) -> Task<Message> {
    in_window(state, window, |state| handle_tabs_message(state, message))
}

/// Updates the tabs the app holds right now, and does what they ask the window to do.
fn handle_tabs_message(state: &mut State, message: tabs::Message) -> Task<Message> {
    let mut context = session::Context {
        store: &state.store,
        secrets: &state.secrets,
        known_hosts: &mut state.known_hosts,
    };
    let mut task =
        tabs::update(&mut state.tabs, message, &mut context, &mut state.recent).map(Message::Tabs);
    if let Some((tab, target)) = state.tabs.take_save_request() {
        state.save_typed_connection(tab, &target);
    }
    if let Some(id) = state.tabs.take_move_request() {
        task = Task::batch([task, move_tab(state, id)]);
    }
    task
}

/// Moves a tab out to a window of its own, or from there back to the main window.
fn move_tab(state: &mut State, id: u64) -> Task<Message> {
    let Some(tab) = state.tabs.take_tab(id) else {
        return Task::none();
    };
    if state.tabs.detached {
        state.returning.push(tab);
        return Task::none();
    }
    open_window(state, tab, None)
}

/// Puts a tab in a new window of its own, at a place on the screen when one is known.
fn open_window(state: &mut State, tab: tabs::Tab, at: Option<Point>) -> Task<Message> {
    state.windows_opened += 1;
    let number = state.windows_opened;
    // Far from the ids of the main window, so a tab can move back without clashing.
    let mut tabs = tabs::State::for_window(number << 32);
    tabs.adopt(tab);
    let mut settings = crate::window_settings(state.preferences.interface_scale, None);
    settings.size = SIZE;
    if let Some(at) = at {
        settings.position = window::Position::Specific(at);
    }
    let (window, opened) = window::open(settings);
    state.detached.push(Window {
        id: window,
        tabs,
        pointer: Point::ORIGIN,
        size: SIZE,
    });
    opened.discard()
}

/// The session tab being carried, if the mouse button goes up with the pointer outside the
/// main window: it is to get a window of its own. Asks where the main window is.
pub(crate) fn dropped_outside(state: &State) -> Task<Message> {
    let (Some(main), Some(id)) = (state.main_window, state.tabs.dragged) else {
        return Task::none();
    };
    let movable = state
        .tabs
        .index_of(id)
        .is_some_and(|index| tabs::State::can_move(&state.tabs.tabs[index]));
    let pointer = state.pointer;
    let outside = pointer.x < 0.0
        || pointer.y < 0.0
        || pointer.x > state.window.width
        || pointer.y > state.window.height;
    if !movable || !outside {
        return Task::none();
    }
    window::position(main).map(move |origin| Message::DroppedOutside(id, pointer, origin))
}

/// Opens the window of a tab let go outside the main window, where the pointer was.
pub(crate) fn move_out_at(
    state: &mut State,
    id: u64,
    pointer: Point,
    origin: Option<Point>,
) -> Task<Message> {
    let Some(tab) = state.tabs.take_tab(id) else {
        return Task::none();
    };
    // A little up and left, so the pointer is over the new window's tab.
    let at =
        origin.map(|origin| Point::new(origin.x + pointer.x - 60.0, origin.y + pointer.y - 30.0));
    open_window(state, tab, at)
}

/// A window is gone. The main one ends the app; one of its own gives its tabs back.
pub(crate) fn on_closed(state: &mut State, window: window::Id) -> Task<Message> {
    if state.main_window == Some(window) {
        return iced::exit();
    }
    let Some(index) = state.detached.iter().position(|entry| entry.id == window) else {
        return Task::none();
    };
    let closed = state.detached.remove(index);
    for tab in closed.tabs.tabs {
        state.tabs.adopt(tab);
    }
    Task::none()
}

#[cfg(test)]
#[path = "detached_tests.rs"]
mod tests;
