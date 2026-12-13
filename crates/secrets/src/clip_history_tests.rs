//! Tests of `clip_history.rs`.

use super::*;

fn texts(history: &ClipHistory) -> Vec<String> {
    history
        .clips()
        .map(|clip| history.reveal(clip.id).unwrap().to_string())
        .collect()
}

#[test]
fn entries_come_back_newest_first() {
    let mut history = ClipHistory::default();
    history.push("one");
    history.push("zwei ż");

    assert_eq!(texts(&history), ["zwei ż", "one"]);
    assert_eq!(history.clips().next().unwrap().characters, 6);
}

#[test]
fn the_text_is_not_kept_in_the_clear() {
    let mut history = ClipHistory::default();
    history.push("hunter2 hunter2");

    let kept = &history.entries[0].ciphertext;

    assert!(!kept.windows(7).any(|window| window == b"hunter2"));
}

#[test]
fn a_repeated_text_moves_to_the_top_instead_of_being_kept_twice() {
    let mut history = ClipHistory::default();
    history.push("a");
    history.push("b");
    history.push("a");

    assert_eq!(texts(&history), ["a", "b"]);
}

#[test]
fn only_the_newest_entries_are_kept() {
    let mut history = ClipHistory::default();
    for number in 0..=MAX_ENTRIES {
        history.push(&number.to_string());
    }

    assert_eq!(history.len(), MAX_ENTRIES);
    assert_eq!(texts(&history).last().unwrap(), "1");
}

#[test]
fn empty_and_huge_texts_are_ignored() {
    let mut history = ClipHistory::default();
    history.push("");
    history.push(&"x".repeat(MAX_BYTES + 1));

    assert!(history.is_empty());
}

#[test]
fn clearing_forgets_everything() {
    let mut history = ClipHistory::default();
    history.push("a");
    let id = history.clips().next().unwrap().id;

    history.clear();

    assert!(history.is_empty());
    assert!(history.reveal(id).is_none());
}
