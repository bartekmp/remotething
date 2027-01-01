//! What the file pane does to put transfers in line: asking the server first,
//! turning folders into their files, and starting what is next.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use remotething_files::EntryKind;

use crate::files_folders;
use crate::files_landing;
use crate::files_menu::name_of;
use crate::files_pane::{Message, State};
use crate::files_transfer;
use crate::i18n::fl;
use crate::transfer_queue::Direction;

/// Asks the server whether the upload would replace a file, before sending anything.
pub(crate) fn check_upload(state: &mut State, local: PathBuf) -> Task<Message> {
    let (Some(files), Some(remote)) = (&state.files, state.upload_target(&local)) else {
        return Task::none();
    };
    let files = Arc::clone(files);
    state.status = None;
    Task::perform(
        async move {
            let exists = files.exists(&remote).await;
            (local, exists.map_err(|error| error.to_string()))
        },
        |(local, exists)| Message::UploadChecked(local, exists),
    )
}

/// Puts an upload of `local`, a file or a folder, in the queue.
pub(crate) fn start_upload(state: &mut State, local: PathBuf) -> Task<Message> {
    let Some(remote) = state.upload_target(&local) else {
        return Task::none();
    };
    state.status = None;
    if local.is_dir() {
        return expand(Direction::Upload, async move {
            let walked =
                tokio::task::spawn_blocking(move || files_folders::uploads(&local, &remote)).await;
            walked
                .map_err(|error| error.to_string())?
                .map_err(|error| error.to_string())
        });
    }
    state.queue.add(Direction::Upload, local, remote);
    start_ready(state)
}

/// Puts a download of the selected file in the queue. The file dialog has asked about replacing
/// a file that is there.
pub(crate) fn start_download(state: &mut State, local: PathBuf) -> Task<Message> {
    let Some(remote) = state.selected_file().map(str::to_string) else {
        return Task::none();
    };
    state.status = None;
    state.queue.add_replacing(local, remote);
    start_ready(state)
}

/// Queues a download of everything selected into the local folder `destination`. A folder
/// brings every file in it, into a folder of the same name.
pub(crate) fn download_into(state: &mut State, destination: PathBuf) -> Task<Message> {
    let Some(files) = state.files.clone() else {
        return Task::none();
    };
    let selected = state.outermost_selected();
    // The names come from the server, so they must be plain before they are joined to a local path.
    if let Some((path, _)) = selected
        .iter()
        .find(|(path, _)| !files_folders::is_plain_name(name_of(path)))
    {
        return state.show_problem(fl!("files-unsafe-name", name = path.as_str()));
    }

    state.status = None;
    let mut tasks = Vec::new();
    let mut downloads = Vec::new();
    let mut names = HashSet::new();
    let mut skipped = Vec::new();
    for (remote, kind) in selected {
        let name = name_of(&remote).to_string();
        let local = destination.join(&name);
        // Two folders can hold files of the same name, and neither may replace the other.
        if !names.insert(name.clone()) {
            skipped.push(name);
        } else if kind == EntryKind::Folder {
            let files = Arc::clone(&files);
            tasks.push(expand(Direction::Download, async move {
                let found = files
                    .files_under(&remote)
                    .await
                    .map_err(|error| error.to_string())?;
                files_folders::downloads(&remote, &local, &found)
            }));
        } else {
            downloads.push((local, remote));
        }
    }
    tasks.push(queue_downloads(state, downloads));
    if !skipped.is_empty() {
        let names = skipped.join(", ");
        tasks.push(state.show_problem(fl!("files-download-exists", names = names)));
    }
    Task::batch(tasks)
}

/// Queues the downloads whose place is free. The others wait for the user's answer.
pub(crate) fn queue_downloads(
    state: &mut State,
    downloads: Vec<(PathBuf, String)>,
) -> Task<Message> {
    for (local, remote) in downloads {
        if files_landing::is_taken(&local) {
            state.pending_downloads.push((local, remote));
        } else {
            state.queue.add(Direction::Download, local, remote);
        }
    }
    start_ready(state)
}

/// The question about files that are there, as it was on the screen: an answer is about those
/// files only. More may have come since, from a folder that took longer to list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asked {
    /// How many questions were answered before it.
    number: u64,
    /// How many files it was about, the oldest ones.
    count: usize,
}

impl Asked {
    /// The question to show now.
    pub(crate) fn now(state: &State) -> Self {
        Self {
            number: state.downloads_answered,
            count: state.pending_downloads.len(),
        }
    }
}

/// Takes out the files that an answer is about: none when that question was answered already.
pub(crate) fn take_answered(state: &mut State, asked: Asked) -> Vec<(PathBuf, String)> {
    if asked.number != state.downloads_answered {
        return Vec::new();
    }
    state.downloads_answered += 1;
    let count = asked.count.min(state.pending_downloads.len());
    state.pending_downloads.drain(..count).collect()
}

/// "Replace" in the question about the files that are there.
pub(crate) fn replace_downloads(state: &mut State, asked: Asked) -> Task<Message> {
    for (local, remote) in take_answered(state, asked) {
        state.queue.add_replacing(local, remote);
    }
    start_ready(state)
}

/// Waits for the files a folder stands for, then hands them over as `Message::Expanded`.
pub(crate) fn expand(
    direction: Direction,
    work: impl Future<Output = Result<Vec<(PathBuf, String)>, String>> + Send + 'static,
) -> Task<Message> {
    Task::perform(work, move |result| Message::Expanded(direction, result))
}

/// Asks for everything that is showing again; folded folders are forgotten.
pub(crate) fn refresh(state: &mut State) -> Task<Message> {
    let mut showing: Vec<String> = state.expanded.iter().cloned().collect();
    showing.push(state.root.clone());
    state.listings.retain(|folder, _| showing.contains(folder));
    Task::batch(showing.iter().map(|folder| state.list_again(folder)))
}

/// Starts the transfers that are next in line, as many as there is room for.
pub(crate) fn start_ready(state: &mut State) -> Task<Message> {
    let Some(files) = state.files.clone() else {
        return Task::none();
    };
    let mut tasks = Vec::new();
    for id in state.queue.take_ready() {
        let Some(job) = state.queue.job(id) else {
            continue;
        };
        let (task, handle) = files_transfer::start(Arc::clone(&files), job);
        state.queue.set_handle(id, handle);
        tasks.push(task);
    }
    Task::batch(tasks)
}
