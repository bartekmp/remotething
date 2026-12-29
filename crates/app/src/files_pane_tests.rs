//! Tests of `files_pane.rs`.

use super::*;
use crate::transfer_queue::JobState;

fn entry(name: &str, kind: EntryKind) -> Entry {
    Entry {
        name: name.to_string(),
        kind,
        size: Some(10),
        modified: None,
        permissions: None,
    }
}

/// A pane whose root `/home/ops` holds a folder `logs` and a file `notes.txt`.
fn loaded() -> State {
    let mut state = State::empty();
    state.root = "/home/ops".to_string();
    let listing = vec![
        entry("logs", EntryKind::Folder),
        entry("notes.txt", EntryKind::File),
    ];
    let listed = Message::Listed("/home/ops".to_string(), Ok(listing));
    let _ = update(&mut state, listed);
    state
}

fn paths(state: &State) -> Vec<String> {
    state
        .rows()
        .into_iter()
        .map(|row| format!("{}{}", "  ".repeat(row.depth), row.path))
        .collect()
}

#[test]
fn the_root_listing_is_shown_flat() {
    assert_eq!(paths(&loaded()), ["/home/ops/logs", "/home/ops/notes.txt"]);
}

#[test]
fn an_unfolded_folder_shows_its_contents_once_they_arrive() {
    let mut state = loaded();

    let _ = update(
        &mut state,
        Message::FolderToggled("/home/ops/logs".to_string()),
    );
    assert_eq!(paths(&state).len(), 2);

    let inside = vec![entry("app.log", EntryKind::File)];
    let listed = Message::Listed("/home/ops/logs".to_string(), Ok(inside));
    let _ = update(&mut state, listed);

    assert_eq!(
        paths(&state),
        [
            "/home/ops/logs",
            "  /home/ops/logs/app.log",
            "/home/ops/notes.txt"
        ]
    );
}

#[test]
fn folding_a_folder_hides_its_contents_again() {
    let mut state = loaded();
    let toggled = || Message::FolderToggled("/home/ops/logs".to_string());
    let _ = update(&mut state, toggled());
    let inside = vec![entry("app.log", EntryKind::File)];
    let _ = update(
        &mut state,
        Message::Listed("/home/ops/logs".to_string(), Ok(inside)),
    );

    let _ = update(&mut state, toggled());

    assert_eq!(paths(&state).len(), 2);
}

#[test]
fn only_a_selected_file_can_be_downloaded() {
    let mut state = loaded();
    assert_eq!(state.selected_file(), None);

    let _ = update(
        &mut state,
        Message::FolderToggled("/home/ops/logs".to_string()),
    );
    assert_eq!(state.selected_file(), None);

    let file = Message::Selected("/home/ops/notes.txt".to_string(), EntryKind::File);
    let _ = update(&mut state, file);
    assert_eq!(state.selected_file(), Some("/home/ops/notes.txt"));
}

#[test]
fn an_upload_goes_into_the_selected_folder_or_beside_the_selected_file() {
    let mut state = loaded();
    assert_eq!(state.upload_folder(), "/home/ops");

    let _ = update(
        &mut state,
        Message::FolderToggled("/home/ops/logs".to_string()),
    );
    assert_eq!(state.upload_folder(), "/home/ops/logs");

    let file = Message::Selected("/home/ops/logs/app.log".to_string(), EntryKind::File);
    let _ = update(&mut state, file);
    assert_eq!(state.upload_folder(), "/home/ops/logs");
}

#[test]
fn a_folder_that_cannot_be_listed_keeps_its_reason() {
    let mut state = loaded();

    let failed = Message::Listed(
        "/home/ops".to_string(),
        Err("permission denied".to_string()),
    );
    let _ = update(&mut state, failed);

    assert!(state.rows().is_empty());
    assert_eq!(
        state.listings.get("/home/ops"),
        Some(&Listing::Failed("permission denied".to_string()))
    );
}

#[test]
fn the_close_button_asks_the_session_to_close_the_pane() {
    let mut state = loaded();

    let (_, event) = update(&mut state, Message::ClosePressed);

    assert_eq!(event, Some(Event::Close));
}

#[test]
fn sizes_are_shown_in_decimal_units() {
    assert_eq!(format_size(512), "512 B");
    assert_eq!(format_size(1_500), "1.5 kB");
    assert_eq!(format_size(20_000_000), "20.0 MB");
    assert_eq!(format_size(3_200_000_000), "3.2 GB");
}

#[test]
fn an_upload_to_a_name_that_is_free_starts_at_once() {
    let mut state = loaded();
    let local = PathBuf::from("/tmp/new.txt");

    let _ = update(&mut state, Message::UploadChecked(local, Ok(false)));

    // No files service in a test, so nothing starts, but nothing is asked either.
    assert_eq!(state.pending_replace, None);
    let job = &state.queue.jobs[0];
    assert_eq!(job.direction, Direction::Upload);
    assert_eq!(job.remote, "/home/ops/new.txt");
}

#[test]
fn a_download_of_the_selected_file_is_queued() {
    let mut state = loaded();
    let _ = update(
        &mut state,
        Message::Selected("/home/ops/notes.txt".to_string(), EntryKind::File),
    );

    let _ = update(
        &mut state,
        Message::DownloadPicked(Some(PathBuf::from("/tmp/notes.txt"))),
    );

    let job = &state.queue.jobs[0];
    assert_eq!(job.direction, Direction::Download);
    assert_eq!(job.remote, "/home/ops/notes.txt");
    assert_eq!(job.local, PathBuf::from("/tmp/notes.txt"));
}

#[test]
fn a_transfer_that_ends_shows_its_result_and_can_be_retried_when_it_failed() {
    let mut state = loaded();
    let _ = update(
        &mut state,
        Message::UploadChecked(PathBuf::from("/tmp/a.txt"), Ok(false)),
    );
    let id = state.queue.jobs[0].id;

    let _ = update(
        &mut state,
        Message::TransferEnded(id, Err("connection lost".to_string())),
    );
    assert_eq!(
        state.queue.job(id).unwrap().state,
        JobState::Failed("connection lost".to_string())
    );

    let _ = update(&mut state, Message::RetryPressed(id));
    let job = state.queue.job(id).unwrap();
    assert_eq!(job.state, JobState::Waiting);
    assert!(job.resume);
}

#[test]
fn clearing_removes_the_transfers_that_are_over() {
    let mut state = loaded();
    let _ = update(
        &mut state,
        Message::UploadChecked(PathBuf::from("/tmp/a.txt"), Ok(false)),
    );
    let id = state.queue.jobs[0].id;
    let _ = update(&mut state, Message::CancelPressed(id));

    let _ = update(&mut state, Message::ClearPressed);

    assert!(state.queue.jobs.is_empty());
}

#[test]
fn an_upload_over_an_existing_file_waits_for_a_yes_and_names_the_remote_path() {
    let mut state = loaded();
    let local = PathBuf::from("/tmp/notes.txt");

    let _ = update(&mut state, Message::UploadChecked(local.clone(), Ok(true)));

    assert_eq!(
        state.pending_replace,
        Some((local, "/home/ops/notes.txt".to_string()))
    );
}

#[test]
fn cancelling_the_question_keeps_the_remote_file_and_clears_the_question() {
    let mut state = loaded();
    let local = PathBuf::from("/tmp/notes.txt");
    let _ = update(&mut state, Message::UploadChecked(local, Ok(true)));

    let _ = update(&mut state, Message::ReplaceCancelled);

    assert_eq!(state.pending_replace, None);
    assert!(state.queue.jobs.is_empty());
}

#[test]
fn confirming_the_question_clears_it_and_goes_on_with_the_upload() {
    let mut state = loaded();
    let local = PathBuf::from("/tmp/notes.txt");
    let _ = update(&mut state, Message::UploadChecked(local, Ok(true)));

    let _ = update(&mut state, Message::ReplaceConfirmed);

    assert_eq!(state.pending_replace, None);
}

#[test]
fn the_target_of_an_upload_follows_the_selection() {
    let mut state = loaded();
    let local = PathBuf::from("/home/me/report.pdf");
    assert_eq!(
        state.upload_target(&local).as_deref(),
        Some("/home/ops/report.pdf")
    );

    let _ = update(
        &mut state,
        Message::FolderToggled("/home/ops/logs".to_string()),
    );

    assert_eq!(
        state.upload_target(&local).as_deref(),
        Some("/home/ops/logs/report.pdf")
    );
}

#[test]
fn a_failed_check_is_shown_and_nothing_is_uploaded() {
    let mut state = loaded();
    let local = PathBuf::from("/tmp/notes.txt");

    let failed = Message::UploadChecked(local, Err("permission denied".to_string()));
    let _ = update(&mut state, failed);

    assert_eq!(
        state.status,
        Some(Status::Failed("permission denied".to_string()))
    );
    assert_eq!(state.pending_replace, None);
}

#[test]
fn the_files_of_a_folder_are_queued_in_order_with_their_direction() {
    let mut state = loaded();
    let pairs = vec![
        (
            PathBuf::from("/tmp/site/a.txt"),
            "/home/ops/site/a.txt".to_string(),
        ),
        (
            PathBuf::from("/tmp/site/b/c.txt"),
            "/home/ops/site/b/c.txt".to_string(),
        ),
    ];

    let _ = update(&mut state, Message::Expanded(Direction::Upload, Ok(pairs)));

    let remotes: Vec<&str> = state
        .queue
        .jobs
        .iter()
        .map(|job| job.remote.as_str())
        .collect();
    assert_eq!(remotes, ["/home/ops/site/a.txt", "/home/ops/site/b/c.txt"]);
    assert!(
        state
            .queue
            .jobs
            .iter()
            .all(|job| job.direction == Direction::Upload)
    );
}

#[test]
fn a_folder_that_cannot_be_read_shows_its_reason_and_queues_nothing() {
    let mut state = loaded();

    let _ = update(
        &mut state,
        Message::Expanded(Direction::Download, Err("permission denied".to_string())),
    );

    assert_eq!(
        state.status,
        Some(Status::Failed("permission denied".to_string()))
    );
    assert!(state.queue.jobs.is_empty());
}

#[test]
fn a_selected_folder_can_be_downloaded_too() {
    let mut state = loaded();
    assert!(!state.can_download());

    let _ = update(
        &mut state,
        Message::Selected("/home/ops/notes.txt".to_string(), EntryKind::File),
    );
    assert!(state.can_download());

    let _ = update(
        &mut state,
        Message::FolderToggled("/home/ops/logs".to_string()),
    );
    assert!(state.can_download());
}

#[test]
fn the_pane_reads_the_folders_again_once_the_last_upload_is_over() {
    let mut state = loaded();
    let _ = update(
        &mut state,
        Message::UploadChecked(PathBuf::from("/tmp/a.txt"), Ok(false)),
    );
    let _ = update(
        &mut state,
        Message::UploadChecked(PathBuf::from("/tmp/b.txt"), Ok(false)),
    );
    let (first, second) = (state.queue.jobs[0].id, state.queue.jobs[1].id);
    let done = || Transferred {
        bytes: 1,
        resumed_from: 0,
    };
    // Make both running, as the started tasks would have.
    state.queue.take_ready();

    let _ = update(&mut state, Message::TransferEnded(first, Ok(done())));
    assert!(state.uploaded, "one is still going, the read waits");
    assert!(state.listings.contains_key("/home/ops"));

    let _ = update(&mut state, Message::TransferEnded(second, Ok(done())));
    assert!(!state.uploaded);
    // Everything was forgotten for the new read (no service in a test to ask again).
    assert!(state.listings.is_empty());
}

fn previewing(path: &str) -> State {
    let mut state = loaded();
    state.preview = Some(Preview {
        name: "notes.txt".to_string(),
        path: path.to_string(),
        content: None,
    });
    state
}

#[test]
fn a_fetched_file_fills_the_open_preview() {
    let mut state = previewing("/home/ops/notes.txt");
    let text = Content::Text {
        text: "hello".to_string(),
        cut: false,
    };

    let _ = update(
        &mut state,
        Message::Previewed("/home/ops/notes.txt".to_string(), Ok(text)),
    );

    let content = state.preview.unwrap().content;
    assert!(matches!(content, Some(Ok(Content::Text { .. }))));
}

#[test]
fn a_file_that_arrives_after_the_preview_moved_on_is_dropped() {
    let mut state = previewing("/home/ops/notes.txt");

    let _ = update(
        &mut state,
        Message::Previewed("/home/ops/other.txt".to_string(), Ok(Content::Binary)),
    );

    assert!(state.preview.unwrap().content.is_none());
}

#[test]
fn closing_the_preview_brings_the_tree_back_and_drops_a_late_file() {
    let mut state = previewing("/home/ops/notes.txt");

    let _ = update(&mut state, Message::PreviewClosed);
    let _ = update(
        &mut state,
        Message::Previewed("/home/ops/notes.txt".to_string(), Ok(Content::Binary)),
    );

    assert!(state.preview.is_none());
}

#[test]
fn only_a_selected_file_can_be_previewed() {
    let mut state = loaded();
    let _ = update(&mut state, Message::PreviewPressed);
    assert!(state.preview.is_none());

    let _ = update(
        &mut state,
        Message::FolderToggled("/home/ops/logs".to_string()),
    );
    let _ = update(&mut state, Message::PreviewPressed);
    assert!(state.preview.is_none());
}

#[test]
fn the_pane_has_a_close_button_unless_it_is_the_whole_tab() {
    assert!(State::empty().closable);
}

#[test]
fn details_are_shown_at_first_and_the_button_hides_and_shows_them() {
    let mut state = loaded();
    assert!(state.details);

    let _ = update(&mut state, Message::DetailsToggled);
    assert!(!state.details);
    let _ = update(&mut state, Message::DetailsToggled);
    assert!(state.details);
}

#[test]
fn details_need_a_pane_with_room_for_the_names_too() {
    let mut widths = crate::files_columns::Widths::saved();

    assert!(!widths.fit_in(320.0));
    assert!(widths.fit_in(520.0));
    widths.drag(crate::files_columns::Column::Modified, -100.0);
    assert!(!widths.fit_in(520.0), "a wider column takes room");
}

#[test]
fn zooming_shows_the_details_and_unzooming_takes_them_away() {
    let mut state = loaded();
    state.details = false;

    let _ = update(&mut state, Message::ZoomToggled);
    assert!(state.zoomed && state.details);

    let _ = update(&mut state, Message::ZoomToggled);
    assert!(!state.zoomed && !state.details);
}

#[test]
fn only_the_pane_beside_a_terminal_is_compact_until_it_is_zoomed() {
    let mut state = loaded();
    state.closable = false;
    assert!(!state.is_compact());

    state.closable = true;
    assert!(state.is_compact());
    let _ = update(&mut state, Message::ZoomToggled);
    assert!(!state.is_compact());
}

#[test]
fn dragging_a_column_edge_resizes_it_within_limits() {
    use crate::files_columns::Column;
    let mut state = loaded();
    let before = state.columns.modified;

    // Moving the pointer without pressing an edge changes nothing.
    let _ = update(&mut state, Message::ColumnMoved(300.0));
    assert_eq!(state.columns.modified, before);

    let _ = update(&mut state, Message::ColumnPressed(Column::Modified));
    let _ = update(&mut state, Message::ColumnMoved(300.0));
    assert_eq!(
        state.columns.modified, before,
        "the first move only marks the start"
    );
    let _ = update(&mut state, Message::ColumnMoved(270.0));
    assert_eq!(
        state.columns.modified,
        before + 30.0,
        "dragging left widens"
    );
    let _ = update(&mut state, Message::ColumnMoved(-5000.0));
    assert_eq!(state.columns.modified, 400.0);
    let _ = update(&mut state, Message::ColumnMoved(5000.0));
    assert_eq!(state.columns.modified, 40.0);

    let _ = update(&mut state, Message::ColumnReleased);
    let _ = update(&mut state, Message::ColumnMoved(0.0));
    assert_eq!(state.columns.modified, 40.0, "released: no more resizing");
}

#[tokio::test]
async fn the_pane_starts_in_the_folder_of_the_shell_or_at_home_when_that_cannot_be_listed() {
    let directory = tempfile::tempdir().unwrap();
    let wanted = directory.path().to_str().unwrap().to_string();
    let files = remotething_files::LocalFs;
    let home = files.home().await.unwrap();

    let start = starting_folder(&files, Some(wanted.clone())).await;
    assert_eq!(start, Ok(wanted.clone()));

    let gone = starting_folder(&files, Some(format!("{wanted}/gone"))).await;
    assert_eq!(gone, Ok(home.clone()));
    assert_eq!(starting_folder(&files, None).await, Ok(home));
}
