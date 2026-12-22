//! Tests of `clipboard_panel.rs`.

use super::*;

fn with_one(text: &str) -> (State, u64) {
    let mut state = State::default();
    state.record(text);
    let id = state.history.clips().next().unwrap().id;
    (state, id)
}

#[test]
fn copy_and_paste_hand_out_the_whole_text() {
    let (mut state, id) = with_one("ls -la");

    let copied = update(&mut state, Message::CopyPressed(id));
    let pasted = update(&mut state, Message::PastePressed(id));

    assert!(matches!(copied, Some(Event::Copy(text)) if text == "ls -la"));
    assert!(matches!(pasted, Some(Event::Paste(text)) if text == "ls -la"));
}

#[test]
fn closing_the_panel_hides_what_was_shown() {
    let (mut state, id) = with_one("secret");
    update(&mut state, Message::Toggled);
    update(&mut state, Message::RevealPressed(id));
    assert_eq!(state.revealed, Some(id));

    update(&mut state, Message::Toggled);

    assert!(!state.open);
    assert_eq!(state.revealed, None);
}

#[test]
fn clear_empties_the_history() {
    let (mut state, id) = with_one("secret");

    update(&mut state, Message::ClearPressed);

    assert!(state.history.is_empty());
    assert!(update(&mut state, Message::CopyPressed(id)).is_none());
}
