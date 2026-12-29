//! Tests of `quit.rs`.

use iced::keyboard::key::{NativeCode, Physical};
use iced::keyboard::{Key, Modifiers, key::Named};
use iced::window;

use super::Message as Answer;
use crate::app::{Message, State, update};
use crate::tabs::{self, Content};

const ONE_CONNECTION: &str = r#"
    [[connection]]
    id = "web-01"
    name = "web-01"
    protocol = "ssh"
    host = "web-01.example.net"
"#;

/// A state with a main window and one SSH tab, which is not connected yet.
fn state_with_a_tab(directory: &tempfile::TempDir) -> (State, window::Id) {
    let path = directory.path().join("connections.toml");
    std::fs::write(&path, ONE_CONNECTION).unwrap();
    let store = remotething_core::Store::load(&path).unwrap();
    let mut state = State::new(
        path,
        Ok(store),
        std::sync::Arc::new(remotething_secrets::MemoryStore::new()),
        None,
    );
    let main = window::Id::unique();
    state.main_window = Some(main);
    let _ = state.open("web-01");
    (state, main)
}

fn connect(state: &mut State) {
    let Content::Session(session) = &mut state.tabs.tabs[0].content else {
        panic!("the tab holds a session");
    };
    session.connect_for_test();
}

fn press(state: &mut State, window: window::Id, key: Named) {
    let pressed = Message::KeyPressed {
        key: Key::Named(key),
        physical: Physical::Unidentified(NativeCode::Unidentified),
        modifiers: Modifiers::empty(),
        text: None,
        captured: false,
    };
    let _ = update(state, Message::In(window, Box::new(pressed)));
}

#[test]
fn closing_the_app_without_an_active_connection_does_not_ask() {
    let directory = tempfile::tempdir().unwrap();
    let (mut state, main) = state_with_a_tab(&directory);

    let task = update(&mut state, Message::CloseRequested(main));

    assert!(!state.confirming_quit);
    assert_eq!(task.units(), 1, "the window is closed");
}

#[test]
fn closing_the_app_with_an_active_connection_asks() {
    let directory = tempfile::tempdir().unwrap();
    let (mut state, main) = state_with_a_tab(&directory);
    connect(&mut state);

    let _ = update(&mut state, Message::CloseRequested(main));
    assert!(state.confirming_quit);

    let task = update(&mut state, Message::Quit(Answer::Cancelled));
    assert!(!state.confirming_quit);
    assert_eq!(task.units(), 0, "the window stays");

    let _ = update(&mut state, Message::CloseRequested(main));
    let task = update(&mut state, Message::Quit(Answer::Confirmed));
    assert_eq!(task.units(), 1, "the window is closed");
}

#[test]
fn an_active_connection_in_a_window_of_its_own_counts_too() {
    let directory = tempfile::tempdir().unwrap();
    let (mut state, main) = state_with_a_tab(&directory);
    connect(&mut state);
    let _ = update(&mut state, Message::Tabs(tabs::Message::MenuRequested(0)));
    let _ = update(&mut state, Message::Tabs(tabs::Message::MenuMovePressed));
    let own = state.detached[0].id;

    // Closing that window only gives its tab back, so it does not ask.
    let _ = update(&mut state, Message::CloseRequested(own));
    assert!(!state.confirming_quit);

    let _ = update(&mut state, Message::CloseRequested(main));
    assert!(state.confirming_quit);

    // Enter in the other window is typed into its terminal: it is not an answer.
    press(&mut state, own, Named::Enter);
    assert!(state.confirming_quit);
}

#[test]
fn escape_keeps_the_app_open_and_other_keys_are_swallowed() {
    let directory = tempfile::tempdir().unwrap();
    let (mut state, main) = state_with_a_tab(&directory);
    connect(&mut state);
    let _ = update(&mut state, Message::CloseRequested(main));

    press(&mut state, main, Named::F1);
    assert!(state.confirming_quit);
    assert!(!state.shortcuts_open);

    press(&mut state, main, Named::Escape);
    assert!(!state.confirming_quit);
}
