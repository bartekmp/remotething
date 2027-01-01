//! Tests of `files_selection.rs`: picking rows with Ctrl and Shift, and what is done to them.

use std::path::Path;
use std::sync::Arc;

use iced::keyboard::Modifiers;
use remotething_files::LocalFs;

use super::*;
use crate::files_menu::{self, Action};
use crate::files_pane::{Message, Status, update};
use crate::files_queueing::{Asked, download_into};
use crate::transfer_queue::Direction;

fn entry(name: &str, kind: EntryKind) -> Entry {
    Entry {
        name: name.to_string(),
        kind,
        size: None,
        modified: None,
        permissions: None,
    }
}

/// `/srv` with an open folder `logs` (holding `a.log` and `b.log`), two files and a socket.
fn pane() -> State {
    let mut state = State::empty();
    state.root = "/srv".to_string();
    state.expanded.insert("/srv/logs".to_string());
    let root = vec![
        entry("logs", EntryKind::Folder),
        entry("one.txt", EntryKind::File),
        entry("socket", EntryKind::Other),
        entry("two.txt", EntryKind::File),
    ];
    let logs = vec![
        entry("a.log", EntryKind::File),
        entry("b.log", EntryKind::File),
    ];
    let _ = update(&mut state, Message::Listed("/srv".to_string(), Ok(root)));
    let listed = Message::Listed("/srv/logs".to_string(), Ok(logs));
    let _ = update(&mut state, listed);
    state
}

fn click(state: &mut State, path: &str, modifiers: Modifiers) {
    let rows = state.rows();
    let row = rows.iter().find(|row| row.path == path).unwrap();
    state.modifiers = modifiers;
    let pressed = Message::RowPressed(path.to_string(), row.entry.kind);
    let _ = update(state, pressed);
}

fn selected(state: &State) -> Vec<&str> {
    state
        .selected
        .iter()
        .map(|(path, _)| path.as_str())
        .collect()
}

#[test]
fn ctrl_adds_and_removes_rows_and_a_plain_click_starts_over() {
    let mut state = pane();

    click(&mut state, "/srv/one.txt", Modifiers::empty());
    click(&mut state, "/srv/two.txt", Modifiers::COMMAND);
    assert_eq!(selected(&state), ["/srv/one.txt", "/srv/two.txt"]);

    click(&mut state, "/srv/one.txt", Modifiers::COMMAND);
    assert_eq!(selected(&state), ["/srv/two.txt"]);

    click(&mut state, "/srv/logs", Modifiers::COMMAND);
    assert!(state.expanded.contains("/srv/logs"), "Ctrl does not fold");
    click(&mut state, "/srv/one.txt", Modifiers::empty());
    assert_eq!(selected(&state), ["/srv/one.txt"]);
}

#[test]
fn shift_selects_from_the_last_picked_row_without_special_files() {
    let mut state = pane();

    click(&mut state, "/srv/logs/b.log", Modifiers::empty());
    click(&mut state, "/srv/two.txt", Modifiers::SHIFT);
    assert_eq!(
        selected(&state),
        ["/srv/logs/b.log", "/srv/one.txt", "/srv/two.txt"]
    );

    // The range starts at the same row, now upwards.
    click(&mut state, "/srv/logs/a.log", Modifiers::SHIFT);
    assert_eq!(selected(&state), ["/srv/logs/b.log", "/srv/logs/a.log"]);
}

#[test]
fn picking_files_in_a_folder_that_was_just_opened_leaves_the_folder_out() {
    let mut state = pane();
    state.select_only("/srv/logs".to_string(), EntryKind::Folder);

    click(&mut state, "/srv/logs/a.log", Modifiers::COMMAND);
    click(&mut state, "/srv/logs/b.log", Modifiers::COMMAND);

    assert_eq!(selected(&state), ["/srv/logs/a.log", "/srv/logs/b.log"]);
}

#[test]
fn a_right_click_keeps_a_selection_it_is_part_of() {
    let mut state = pane();
    click(&mut state, "/srv/one.txt", Modifiers::empty());
    click(&mut state, "/srv/two.txt", Modifiers::COMMAND);

    files_menu::open(&mut state, "/srv/one.txt".to_string(), EntryKind::File);
    assert_eq!(state.selected.len(), 2);

    files_menu::open(&mut state, "/srv/logs/a.log".to_string(), EntryKind::File);
    assert_eq!(selected(&state), ["/srv/logs/a.log"]);
}

#[test]
fn several_rows_only_offer_download_and_delete() {
    assert_eq!(
        files_menu::ACTIONS_FOR_MANY,
        [Action::Download, Action::Delete]
    );
}

#[test]
fn rows_that_are_gone_after_a_refresh_are_not_selected_and_close_the_question() {
    let mut state = pane();
    click(&mut state, "/srv/one.txt", Modifiers::empty());
    click(&mut state, "/srv/two.txt", Modifiers::COMMAND);
    files_menu::open(&mut state, "/srv/one.txt".to_string(), EntryKind::File);
    let _ = files_menu::choose(&mut state, Action::Delete);

    let left = vec![entry("two.txt", EntryKind::File)];
    let _ = update(&mut state, Message::Listed("/srv".to_string(), Ok(left)));

    assert_eq!(selected(&state), ["/srv/two.txt"]);
    assert!(state.menu.is_none());
}

fn text_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[tokio::test]
async fn deleting_takes_the_contents_before_the_folder_and_goes_on_after_a_failure() {
    let directory = tempfile::tempdir().unwrap();
    let root = text_path(directory.path());
    for folder in ["full", "kept"] {
        std::fs::create_dir(directory.path().join(folder)).unwrap();
        std::fs::write(directory.path().join(folder).join("x.txt"), "x").unwrap();
    }
    std::fs::write(directory.path().join("last.txt"), "x").unwrap();
    let rows = vec![
        (format!("{root}/full"), EntryKind::Folder),
        (format!("{root}/full/x.txt"), EntryKind::File),
        // Not empty, and its file is not selected.
        (format!("{root}/kept"), EntryKind::Folder),
        (format!("{root}/last.txt"), EntryKind::File),
    ];

    let (folders, problem) = files_menu::delete_all(Arc::new(LocalFs), rows).await;

    assert!(!directory.path().join("full").exists());
    assert!(!directory.path().join("last.txt").exists());
    assert!(directory.path().join("kept/x.txt").exists());
    assert_eq!(folders, [root], "a deleted folder is not read again");
    assert!(problem.unwrap().contains("kept"));
}

/// A pane on this disk's files, with a folder `server` to download from and `here` to save in.
fn disk() -> (tempfile::TempDir, State, String) {
    let directory = tempfile::tempdir().unwrap();
    let server = directory.path().join("server");
    std::fs::create_dir_all(server.join("logs")).unwrap();
    std::fs::create_dir_all(directory.path().join("here/logs")).unwrap();
    for name in ["old.txt", "logs/new.log", "logs/old.log"] {
        std::fs::write(server.join(name), "theirs").unwrap();
    }
    for name in ["old.txt", "logs/old.log"] {
        std::fs::write(directory.path().join("here").join(name), "mine").unwrap();
    }
    let mut state = State::empty();
    state.files = Some(Arc::new(LocalFs));
    let server = text_path(&server);
    (directory, state, server)
}

fn remotes(state: &State) -> Vec<&str> {
    let jobs = state.queue.jobs.iter();
    jobs.map(|job| job.remote.as_str()).collect()
}

#[tokio::test]
async fn files_that_exist_here_wait_for_an_answer_also_inside_folders() {
    let (directory, mut state, server) = disk();
    let here = directory.path().join("here");
    state.selected = vec![(format!("{server}/old.txt"), EntryKind::File)];
    let _ = download_into(&mut state, here.clone());

    // What the folder `logs` turns into once it is listed.
    let in_logs = ["new.log", "old.log"].map(|name| {
        let local = here.join("logs").join(name);
        (local, format!("{server}/logs/{name}"))
    });
    let expanded = Message::Expanded(Direction::Download, Ok(in_logs.to_vec()));
    let _ = update(&mut state, expanded);
    assert_eq!(remotes(&state), [format!("{server}/logs/new.log")]);
    assert_eq!(state.pending_downloads.len(), 2);

    let replace = Message::DownloadsReplace(Asked::now(&state));
    let _ = update(&mut state, replace);
    assert_eq!(state.queue.jobs.len(), 3);
    assert!(state.queue.jobs[1].replace && state.queue.jobs[2].replace);
    assert!(!state.queue.jobs[0].replace);
    assert!(state.pending_downloads.is_empty());
}

#[tokio::test]
async fn skipping_keeps_the_files_that_exist_here() {
    let (directory, mut state, server) = disk();
    state.selected = vec![(format!("{server}/old.txt"), EntryKind::File)];
    let _ = download_into(&mut state, directory.path().join("here"));

    let skip = Message::DownloadsSkip(Asked::now(&state));
    let _ = update(&mut state, skip);

    assert!(state.queue.jobs.is_empty());
    assert!(state.pending_downloads.is_empty());
}

#[tokio::test]
async fn an_answer_is_only_about_the_files_that_were_asked_about() {
    let (directory, mut state, server) = disk();
    let here = directory.path().join("here");
    state.selected = vec![(format!("{server}/old.txt"), EntryKind::File)];
    let _ = download_into(&mut state, here.clone());
    let replace = || Message::DownloadsReplace(Asked::now(&state));
    let (answer, again) = (replace(), replace());

    // A folder is listed after the question was drawn and before the click arrives.
    let late = vec![(here.join("logs/old.log"), format!("{server}/logs/old.log"))];
    let _ = update(&mut state, Message::Expanded(Direction::Download, Ok(late)));
    let _ = update(&mut state, answer);
    let _ = update(&mut state, again);

    assert_eq!(remotes(&state), [format!("{server}/old.txt")]);
    assert_eq!(state.pending_downloads.len(), 1, "gets its own question");
}

#[tokio::test]
async fn two_selected_files_of_one_name_do_not_replace_each_other() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = State::empty();
    state.files = Some(Arc::new(LocalFs));
    state.selected = ["/srv/a/same.txt", "/srv/b/same.txt"]
        .map(|path| (path.to_string(), EntryKind::File))
        .to_vec();

    let _ = download_into(&mut state, directory.path().to_path_buf());

    assert_eq!(remotes(&state), ["/srv/a/same.txt"]);
    assert!(matches!(&state.status, Some(Status::Failed(reason)) if reason.contains("same.txt")));
}

#[test]
fn what_is_inside_a_selected_folder_comes_with_it() {
    let mut state = pane();
    click(&mut state, "/srv/logs/b.log", Modifiers::empty());
    click(&mut state, "/srv/logs", Modifiers::SHIFT);
    click(&mut state, "/srv/one.txt", Modifiers::COMMAND);

    let outermost = state.outermost_selected();

    let paths: Vec<_> = outermost.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(paths, ["/srv/logs", "/srv/one.txt"]);
    assert!(!is_inside("/srv/logs2", "/srv/logs"));
}

#[tokio::test]
async fn a_refresh_keeps_showing_the_list_the_selection_and_the_open_folders() {
    let mut state = pane();
    state.files = Some(Arc::new(LocalFs));
    click(&mut state, "/srv/logs/b.log", Modifiers::empty());
    let before = state.rows();

    let (reading, _) = update(&mut state, Message::RefreshPressed);

    assert_eq!(reading.units(), 2, "the root and the open folder");
    assert_eq!(state.rows(), before, "nothing goes away while it is read");
    assert_eq!(selected(&state), ["/srv/logs/b.log"]);
}

#[test]
fn a_folder_that_is_gone_takes_what_was_picked_and_open_in_it_along() {
    let mut state = pane();
    click(&mut state, "/srv/logs/b.log", Modifiers::empty());

    let left = vec![entry("one.txt", EntryKind::File)];
    let _ = update(&mut state, Message::Listed("/srv".to_string(), Ok(left)));

    assert!(state.selected.is_empty());
    assert!(state.expanded.is_empty());
    assert!(!state.listings.contains_key("/srv/logs"));
}

#[test]
fn the_entry_that_leads_to_a_path_is_found() {
    assert_eq!(child_on_the_way("/", "/srv/logs/a"), Some("/srv"));
    assert_eq!(child_on_the_way("/srv", "/srv/logs/a"), Some("/srv/logs"));
    assert_eq!(
        child_on_the_way("/srv", "/srv/one.txt"),
        Some("/srv/one.txt")
    );
    assert_eq!(child_on_the_way("/srv", "/srv"), None);
    assert_eq!(child_on_the_way("/srv", "/srv2/a"), None);
}
