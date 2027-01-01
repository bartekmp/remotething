//! Tests of `detached.rs`.

use iced::{keyboard, window};

use super::{dropped_on_main, dropped_outside};
use crate::app::{Message, State, update};
use crate::tabs;

const ONE_CONNECTION: &str = r#"
    [[connection]]
    id = "web-01"
    name = "web-01"
    protocol = "ssh"
    host = "web-01.example.net"
"#;

/// A state with one SSH tab open in the main window.
fn state_with_a_tab(directory: &tempfile::TempDir) -> State {
    let path = directory.path().join("connections.toml");
    std::fs::write(&path, ONE_CONNECTION).unwrap();
    let store = remotething_core::Store::load(&path).unwrap();
    let mut state = State::new(
        path,
        Ok(store),
        std::sync::Arc::new(remotething_secrets::MemoryStore::new()),
        None,
    );
    let _ = state.open("web-01");
    state
}

/// What the main window falls back to when its last tab is gone.
fn shows_only_a_new_tab(state: &State) -> bool {
    matches!(
        state.tabs.tabs.as_slice(),
        [only] if matches!(only.content, tabs::Content::Launcher(_))
    )
}

/// Moves the only tab to a window of its own, the way its menu does.
fn move_out(state: &mut State) -> window::Id {
    let _ = update(state, Message::Tabs(tabs::Message::MenuRequested(0)));
    let _ = update(state, Message::Tabs(tabs::Message::MenuMovePressed));
    state.detached[0].id
}

#[test]
fn a_tab_moved_out_leaves_the_main_window_and_fills_a_new_one() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_with_a_tab(&directory);

    let window = move_out(&mut state);

    assert!(shows_only_a_new_tab(&state));
    assert_eq!(state.detached.len(), 1);
    assert_eq!(state.tabs_of(window).tabs.len(), 1);
}

#[test]
fn moving_a_tab_back_closes_the_empty_window() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_with_a_tab(&directory);
    let window = move_out(&mut state);

    let _ = update(
        &mut state,
        Message::Detached(window, tabs::Message::MenuRequested(0)),
    );
    let _ = update(
        &mut state,
        Message::Detached(window, tabs::Message::MenuMovePressed),
    );

    assert_eq!(state.tabs.tabs.len(), 1);
    assert!(state.detached.is_empty());
}

#[test]
fn closing_a_window_of_its_own_gives_its_tabs_back() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_with_a_tab(&directory);
    let window = move_out(&mut state);

    let _ = update(&mut state, Message::WindowClosed(window));

    assert_eq!(state.tabs.tabs.len(), 1);
    assert!(state.detached.is_empty());
}

#[test]
fn keys_go_to_the_tabs_of_the_window_they_were_pressed_in() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_with_a_tab(&directory);
    let window = move_out(&mut state);
    let pressed = Message::KeyPressed {
        key: keyboard::Key::Character("t".into()),
        physical: keyboard::key::Physical::Unidentified(keyboard::key::NativeCode::Unidentified),
        modifiers: keyboard::Modifiers::CTRL | keyboard::Modifiers::SHIFT,
        text: None,
        captured: false,
    };

    // Ctrl+Shift+T opens a new tab: in the window of its own, not in the main one.
    let _ = update(&mut state, Message::In(window, Box::new(pressed)));

    assert_eq!(state.tabs_of(window).tabs.len(), 2);
    assert!(shows_only_a_new_tab(&state));
}

#[test]
fn pages_and_new_tabs_stay_in_the_main_window() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_with_a_tab(&directory);
    let _ = state.tabs.open_launcher();
    let index = state.tabs.tabs.len() - 1;

    let _ = update(
        &mut state,
        Message::Tabs(tabs::Message::MenuRequested(index)),
    );
    let _ = update(&mut state, Message::Tabs(tabs::Message::MenuMovePressed));

    assert!(state.detached.is_empty());
}

#[test]
fn a_window_opened_after_another_closed_gets_ids_of_its_own() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_with_a_tab(&directory);
    let _ = state.open("web-01");
    // Two windows, then the first one closes.
    let _ = update(&mut state, Message::Tabs(tabs::Message::MenuRequested(0)));
    let _ = update(&mut state, Message::Tabs(tabs::Message::MenuMovePressed));
    let first = state.detached[0].id;
    let _ = update(&mut state, Message::Tabs(tabs::Message::MenuRequested(0)));
    let _ = update(&mut state, Message::Tabs(tabs::Message::MenuMovePressed));
    let _ = update(&mut state, Message::WindowClosed(first));

    // A third window, while the second is still open.
    let _ = state.open("web-01");
    let _ = update(&mut state, Message::Tabs(tabs::Message::MenuRequested(1)));
    let _ = update(&mut state, Message::Tabs(tabs::Message::MenuMovePressed));

    let ids: Vec<u64> = state
        .detached
        .iter()
        .map(|window| window.tabs.next_id)
        .collect();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
}

#[test]
fn a_tab_let_go_outside_the_main_window_opens_a_window_where_it_was_dropped() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_with_a_tab(&directory);
    let id = state.tabs.tabs[0].id;

    let _ = update(
        &mut state,
        Message::DroppedOutside(
            id,
            iced::Point::new(1300.0, 200.0),
            Some(iced::Point::ORIGIN),
        ),
    );

    assert!(shows_only_a_new_tab(&state));
    assert_eq!(state.detached.len(), 1);
}

#[test]
fn only_a_carried_session_tab_dropped_outside_asks_for_a_window() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_with_a_tab(&directory);
    state.main_window = Some(window::Id::unique());
    state.window = iced::Size::new(1000.0, 700.0);
    state.pointer = iced::Point::new(1200.0, 100.0);

    // Nothing is carried.
    assert_eq!(dropped_outside(&state).units(), 0);

    state.tabs.dragged = Some(state.tabs.tabs[0].id);
    assert_eq!(dropped_outside(&state).units(), 1);

    // The pointer is inside the window.
    state.pointer = iced::Point::new(500.0, 100.0);
    assert_eq!(dropped_outside(&state).units(), 0);

    // A new tab page cannot move.
    state.pointer = iced::Point::new(1200.0, 100.0);
    let _ = state.tabs.open_launcher();
    state.tabs.dragged = Some(state.tabs.tabs[1].id);
    assert_eq!(dropped_outside(&state).units(), 0);
}

#[test]
fn a_tab_let_go_over_the_main_window_goes_back_and_the_empty_window_closes() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_with_a_tab(&directory);
    let window = move_out(&mut state);
    let tab = state.tabs_of(window).tabs[0].id;

    // Let go somewhere else: nothing happens.
    let _ = update(&mut state, Message::DroppedOnMain(window, tab, false));
    assert_eq!(state.detached.len(), 1);

    let _ = update(&mut state, Message::DroppedOnMain(window, tab, true));
    assert_eq!(state.tabs.tabs.len(), 1);
    assert!(state.detached.is_empty());
}

#[test]
fn a_tab_carried_out_of_its_window_asks_where_the_windows_are() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_with_a_tab(&directory);
    move_out(&mut state);
    state.main_window = Some(window::Id::unique());
    state.detached[0].size = iced::Size::new(900.0, 650.0);
    let carried = state.detached[0].tabs.tabs[0].id;
    state.detached[0].tabs.dragged = Some(carried);

    // The pointer is still inside its own window: the tab is only being moved there.
    state.detached[0].pointer = iced::Point::new(100.0, 40.0);
    assert_eq!(dropped_on_main(&state).units(), 0);

    state.detached[0].pointer = iced::Point::new(-300.0, 40.0);
    assert_eq!(dropped_on_main(&state).units(), 1);
}
