//! The file pane of a session: the remote folders as a tree, with upload and
//! download. Drawing is in `files_view.rs`.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use remotething_files::{Entry, EntryKind, Progress, RemoteFs, ScpFs, SftpFs, Transferred};
use remotething_remote::ssh::Connection;

use crate::file_dialog;
use crate::file_preview::Content;
use crate::files_dual;
use crate::files_menu::{self, Action, Menu};
use crate::files_preview::{self, Preview};
use crate::files_queueing::{
    Asked, check_upload, download_into, queue_downloads, refresh, replace_downloads,
    start_download, start_ready, start_upload, take_answered,
};
use crate::i18n::fl;
use crate::transfer_queue::{Direction, Queue};

/// How long a problem stays at the bottom: enough to read two lines twice.
const PROBLEM_SHOWN_FOR: std::time::Duration = std::time::Duration::from_secs(10);

/// What is known about the contents of one folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Listing {
    Loading,
    Loaded(Vec<Entry>),
    Failed(String),
}

/// One visible line of the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub depth: usize,
    /// The full remote path.
    pub path: String,
    pub entry: Entry,
}

pub struct State {
    /// `None` until the server's file service has started.
    pub(crate) files: Option<Arc<dyn RemoteFs>>,
    /// The folder shown at the top of the tree.
    pub(crate) root: String,
    pub(crate) listings: HashMap<String, Listing>,
    pub(crate) expanded: HashSet<String>,
    /// The highlighted rows, as path and kind. The last one is where the keyboard is.
    pub(crate) selected: Vec<(String, EntryKind)>,
    /// The row picked last without Shift, where a range starts.
    pub(crate) anchor: Option<String>,
    /// The Ctrl, Shift and other such keys that are down, for clicks on rows.
    pub(crate) modifiers: iced::keyboard::Modifiers,
    /// The uploads and downloads of this pane, waiting, running and over.
    pub(crate) queue: Queue,
    /// An upload ended since the folders were last read again.
    pub(crate) uploaded: bool,
    /// The file being previewed, which then takes the place of the tree.
    pub(crate) preview: Option<Preview>,
    /// The context menu under a row, while it is open.
    pub(crate) menu: Option<Menu>,
    /// Whether the pane has a close button: not when it is the whole tab.
    pub(crate) closable: bool,
    /// True when the pane fills the whole tab instead of sitting beside the terminal.
    pub(crate) zoomed: bool,
    /// Whether the left edge of the pane is being dragged.
    pub(crate) resizing: bool,
    /// Whether rows show permissions and modification time.
    pub(crate) details: bool,
    /// How wide the detail columns are.
    pub(crate) columns: crate::files_columns::Widths,
    /// The column edge being dragged, until the button is released.
    pub(crate) column_drag: Option<crate::files_columns::Drag>,
    /// An upload waiting for a yes, because its remote file exists: local file and remote path.
    pub(crate) pending_replace: Option<(PathBuf, String)>,
    /// Downloads waiting for a yes, because their local file exists: local file and remote path.
    pub(crate) pending_downloads: Vec<(PathBuf, String)>,
    /// How many questions about those were answered.
    pub(crate) downloads_answered: u64,
    /// The last problem or result, shown at the bottom.
    pub(crate) status: Option<Status>,
    /// How many problems were shown, so an old timer does not take away a newer one.
    pub(crate) problem_count: u64,
    /// The local pane shown beside this one, when there is one.
    pub(crate) other: Option<Box<State>>,
    /// Whether this pane is the local disk: it has no upload or download of its own.
    pub(crate) is_local: bool,
    /// A download ended since the other pane was last read again.
    pub(crate) downloaded: bool,
    /// Whether the keyboard is in the local pane rather than this one.
    pub(crate) focus_other: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Status {
    Failed(String),
}

/// The started file service on its way to the window.
#[derive(Clone)]
pub struct Ready {
    files: Arc<dyn RemoteFs>,
    /// The folder to show first.
    start: String,
}

impl std::fmt::Debug for Ready {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "Ready({})", self.start)
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Opened(Result<Ready, String>),
    Listed(String, Result<Vec<Entry>, String>),
    FolderToggled(String),
    Selected(String, EntryKind),
    /// A click on a row. Ctrl adds it to the selection, Shift selects up to it.
    RowPressed(String, EntryKind),
    UpPressed,
    RefreshPressed,
    UploadPressed,
    /// The local file to upload, or `None` when the dialog was cancelled.
    UploadPicked(Option<PathBuf>),
    /// Whether the remote file an upload would write already exists.
    UploadChecked(PathBuf, Result<bool, String>),
    /// "Replace" in the question about overwriting.
    ReplaceConfirmed,
    /// "Cancel" in the question about overwriting.
    ReplaceCancelled,
    DownloadPressed,
    /// "Replace" in the question about downloads whose files exist here.
    DownloadsReplace(Asked),
    /// "Skip" in that question.
    DownloadsSkip(Asked),
    UploadFolderPressed,
    /// A right-click on a row: its path and kind.
    MenuOpened(String, EntryKind),
    MenuChosen(Action),
    MenuTyped(String),
    /// Enter, or the confirm button of the menu.
    MenuSubmitted,
    MenuDismissed,
    /// A rename, new folder or delete ended: the folder to read again, or the reason it failed.
    OperationDone(Result<String, String>),
    /// Deleting ended: the folders to read again, and what went wrong, if anything.
    DeleteDone(Vec<String>, Option<String>),
    PreviewPressed,
    /// The previewed file, fetched: its path and what it turned into.
    Previewed(String, Result<Content, String>),
    PreviewClosed,
    /// The problem with this number was shown long enough.
    ProblemExpired(u64),
    /// Where to save the downloaded folder, or `None` when the dialog was cancelled.
    DownloadFolderPicked(Option<PathBuf>),
    /// The files a folder stands for, ready to queue: local file and remote path.
    Expanded(Direction, Result<Vec<(PathBuf, String)>, String>),
    /// Where to save the download, or `None` when the dialog was cancelled.
    DownloadPicked(Option<PathBuf>),
    /// How far a running transfer has come.
    TransferProgress(u64, Progress),
    /// A transfer ended, with its result.
    TransferEnded(u64, Result<Transferred, String>),
    /// "Cancel" on a transfer.
    CancelPressed(u64),
    /// "Retry" on a failed or cancelled transfer.
    RetryPressed(u64),
    /// "Clear" on the list of transfers.
    ClearPressed,
    ClosePressed,
    /// The "Zoom" button: fill the whole tab with the pane, or go back beside the terminal.
    ZoomToggled,
    /// The "This computer" button: show the local pane beside this one, or hide it.
    LocalToggled,
    /// The "Details" button: show or hide permissions and modification time.
    DetailsToggled,
    /// The left edge of a detail column was pressed in the header.
    ColumnPressed(crate::files_columns::Column),
    /// The pointer moved across the header, to this x.
    ColumnMoved(f32),
    /// The button was released, or the pointer left the header.
    ColumnReleased,
    /// The left edge of the pane beside a terminal is dragged.
    Edge(crate::side_pane::Edge),
    /// A message for the local pane.
    Other(Box<Message>),
    /// "Copy to this computer": the selection here goes into the local folder.
    CopyToLocalPressed,
    /// "Copy to the server": the local selection goes into the folder here.
    CopyToRemotePressed,
}

/// What the pane asks its session to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Close,
}

impl State {
    /// True for the narrow pane beside a terminal: icons for buttons, no second pane.
    pub(crate) fn is_compact(&self) -> bool {
        self.closable && !self.zoomed
    }

    /// Starts the file service on the session's connection.
    pub fn open(connection: Connection) -> (Self, Task<Message>) {
        Self::open_with(Self::connect(connection), async { None })
    }

    /// The same, starting in the folder that the shell on this connection is in.
    pub fn open_at_shell(connection: Connection) -> (Self, Task<Message>) {
        let shell = connection.clone();
        Self::open_with(Self::connect(connection), async move {
            shell.shell_folder().await
        })
    }

    async fn connect(connection: Connection) -> Result<Arc<dyn RemoteFs>, String> {
        // A server without SFTP is still reachable with scp and shell commands.
        let files: Arc<dyn RemoteFs> = match SftpFs::open(&connection).await {
            Ok(files) => Arc::new(files),
            Err(sftp_error) => match ScpFs::open(&connection).await {
                Ok(files) => Arc::new(files),
                Err(_) => return Err(sftp_error.to_string()),
            },
        };
        Ok(files)
    }

    /// Shows the files of an already connected file system.
    pub fn browse(files: Arc<dyn RemoteFs>) -> (Self, Task<Message>) {
        Self::open_with(async move { Ok(files) }, async { None })
    }

    fn open_with(
        connect: impl Future<Output = Result<Arc<dyn RemoteFs>, String>> + Send + 'static,
        wanted: impl Future<Output = Option<String>> + Send + 'static,
    ) -> (Self, Task<Message>) {
        let task = Task::perform(
            async move {
                let (files, wanted) = tokio::join!(connect, wanted);
                let files = files?;
                let start = starting_folder(files.as_ref(), wanted).await?;
                Ok(Ready { files, start })
            },
            Message::Opened,
        );
        (Self::empty(), task)
    }

    pub(crate) fn empty() -> Self {
        Self {
            files: None,
            root: String::new(),
            listings: HashMap::new(),
            expanded: HashSet::new(),
            selected: Vec::new(),
            anchor: None,
            modifiers: iced::keyboard::Modifiers::default(),
            queue: Queue::default(),
            uploaded: false,
            preview: None,
            menu: None,
            closable: true,
            zoomed: false,
            resizing: false,
            details: true,
            columns: crate::files_columns::Widths::saved(),
            column_drag: None,
            pending_replace: None,
            pending_downloads: Vec::new(),
            downloads_answered: 0,
            status: None,
            problem_count: 0,
            other: None,
            is_local: false,
            downloaded: false,
            focus_other: false,
        }
    }

    /// Shows a problem at the bottom of the pane for a while.
    pub(crate) fn show_problem(&mut self, reason: String) -> Task<Message> {
        self.status = Some(Status::Failed(reason));
        self.problem_count += 1;
        let count = self.problem_count;
        Task::perform(
            async { tokio::time::sleep(PROBLEM_SHOWN_FOR).await },
            move |()| Message::ProblemExpired(count),
        )
    }

    /// Asks the server for a folder's contents, unless that is already under way.
    pub(crate) fn list(&mut self, folder: &str) -> Task<Message> {
        let Some(files) = &self.files else {
            return Task::none();
        };
        if self.listings.get(folder) == Some(&Listing::Loading) {
            return Task::none();
        }
        self.listings.insert(folder.to_string(), Listing::Loading);
        read_folder(files, folder)
    }

    /// Asks for a folder's contents again. What is known of it stays on the screen until the
    /// answer comes, so the list does not jump.
    pub(crate) fn list_again(&mut self, folder: &str) -> Task<Message> {
        match (&self.files, self.listings.get(folder)) {
            (Some(files), Some(Listing::Loaded(_))) => read_folder(files, folder),
            _ => self.list(folder),
        }
    }
}

fn read_folder(files: &Arc<dyn RemoteFs>, folder: &str) -> Task<Message> {
    let files = Arc::clone(files);
    let folder = folder.to_string();
    Task::perform(
        async move {
            let listed = files.list(&folder).await;
            (folder, listed.map_err(|error| error.to_string()))
        },
        |(folder, listed)| Message::Listed(folder, listed),
    )
}

/// The wanted folder when it can be listed, or else the home folder. The file service may see
/// other folders than the shell, for example when it is locked into one.
async fn starting_folder(files: &dyn RemoteFs, wanted: Option<String>) -> Result<String, String> {
    if let Some(folder) = wanted
        && files.list(&folder).await.is_ok()
    {
        return Ok(folder);
    }
    files.home().await.map_err(|error| error.to_string())
}

/// Whether a message is the user picking something in a pane, which gives that pane the keyboard.
fn is_a_pick(message: &Message) -> bool {
    matches!(
        message,
        Message::Selected(..)
            | Message::RowPressed(..)
            | Message::FolderToggled(_)
            | Message::MenuOpened(..)
    )
}

pub fn update(state: &mut State, message: Message) -> (Task<Message>, Option<Event>) {
    match &message {
        Message::Other(inner) if is_a_pick(inner) => state.focus_other = true,
        message if is_a_pick(message) => state.focus_other = false,
        _ => {}
    }
    let task = match message {
        Message::Opened(Ok(ready)) => {
            state.files = Some(ready.files);
            state.root = ready.start;
            let root = state.root.clone();
            state.list(&root)
        }
        // This one stays: without the file service there is nothing else to show.
        Message::Opened(Err(reason)) => {
            state.status = Some(Status::Failed(reason));
            Task::none()
        }
        Message::Listed(folder, listed) => {
            let listing = match listed {
                Ok(entries) => {
                    state.forget_missing(&folder, &entries);
                    Listing::Loaded(entries)
                }
                Err(reason) => Listing::Failed(reason),
            };
            state.listings.insert(folder, listing);
            Task::none()
        }
        Message::FolderToggled(path) => {
            state.menu = None;
            state.select_only(path.clone(), EntryKind::Folder);
            if state.expanded.remove(&path) {
                Task::none()
            } else {
                state.expanded.insert(path.clone());
                match state.listings.get(&path) {
                    Some(Listing::Loaded(_)) => Task::none(),
                    _ => state.list(&path),
                }
            }
        }
        Message::Selected(path, kind) => {
            state.menu = None;
            state.select_only(path, kind);
            Task::none()
        }
        Message::RowPressed(path, kind) => {
            if state.modifiers.shift() {
                state.menu = None;
                state.select_up_to(&path);
                Task::none()
            } else if state.modifiers.command() {
                state.menu = None;
                state.toggle_selected(path, kind);
                Task::none()
            } else if kind == EntryKind::Folder {
                return update(state, Message::FolderToggled(path));
            } else {
                return update(state, Message::Selected(path, kind));
            }
        }
        Message::UpPressed => match remotething_files::parent(&state.root) {
            Some(parent) => {
                state.menu = None;
                state.root = parent.clone();
                state.clear_selection();
                state.list(&parent)
            }
            None => Task::none(),
        },
        Message::RefreshPressed => {
            state.menu = None;
            refresh(state)
        }
        Message::UploadPressed => Task::perform(
            file_dialog::open_any(fl!("files-upload")),
            Message::UploadPicked,
        ),
        Message::UploadPicked(Some(local)) => check_upload(state, local),
        Message::UploadChecked(local, Ok(false)) => start_upload(state, local),
        Message::UploadChecked(local, Ok(true)) => {
            if let Some(remote) = state.upload_target(&local) {
                state.pending_replace = Some((local, remote));
            }
            Task::none()
        }
        Message::UploadChecked(_, Err(reason)) => state.show_problem(reason),
        Message::ReplaceConfirmed => match state.pending_replace.take() {
            Some((local, _)) => start_upload(state, local),
            None => Task::none(),
        },
        Message::ReplaceCancelled => {
            state.pending_replace = None;
            Task::none()
        }
        Message::DownloadPressed => match state.selected_file() {
            Some(path) => {
                let name = path.rsplit('/').next().unwrap_or(path).to_string();
                let dialog = file_dialog::save_any(fl!("files-download"), name);
                Task::perform(dialog, Message::DownloadPicked)
            }
            None if state.can_download() => Task::perform(
                file_dialog::pick_folder(fl!("files-download-folder")),
                Message::DownloadFolderPicked,
            ),
            None => Task::none(),
        },
        Message::MenuOpened(path, kind) => {
            files_menu::open(state, path, kind);
            Task::none()
        }
        Message::MenuChosen(action) => files_menu::choose(state, action),
        Message::MenuTyped(text) => {
            files_menu::typed(state, text);
            Task::none()
        }
        Message::MenuSubmitted => files_menu::submit(state),
        Message::MenuDismissed => {
            state.menu = None;
            Task::none()
        }
        Message::OperationDone(result) => files_menu::done(state, result),
        Message::DeleteDone(folders, problem) => files_menu::deleted(state, folders, problem),
        Message::PreviewPressed => files_preview::open(state),
        Message::Previewed(path, result) => {
            files_preview::arrived(state, &path, result);
            Task::none()
        }
        Message::ProblemExpired(count) => {
            if count == state.problem_count {
                state.status = None;
            }
            Task::none()
        }
        Message::PreviewClosed => {
            state.preview = None;
            Task::none()
        }
        Message::UploadFolderPressed => Task::perform(
            file_dialog::pick_folder(fl!("files-upload-folder")),
            Message::UploadPicked,
        ),
        Message::DownloadFolderPicked(Some(destination)) => download_into(state, destination),
        Message::Expanded(Direction::Download, Ok(pairs)) => queue_downloads(state, pairs),
        Message::DownloadsReplace(asked) => replace_downloads(state, asked),
        Message::DownloadsSkip(asked) => {
            take_answered(state, asked);
            Task::none()
        }
        Message::Expanded(direction, Ok(pairs)) => {
            for (local, remote) in pairs {
                state.queue.add(direction, local, remote);
            }
            start_ready(state)
        }
        Message::Expanded(_, Err(reason)) => state.show_problem(reason),
        Message::DownloadPicked(Some(local)) => start_download(state, local),
        // A cancelled dialog.
        Message::UploadPicked(None)
        | Message::DownloadPicked(None)
        | Message::DownloadFolderPicked(None) => Task::none(),
        Message::TransferProgress(id, progress) => {
            state.queue.progress(id, progress);
            Task::none()
        }
        Message::TransferEnded(id, result) => {
            let was_upload = state
                .queue
                .job(id)
                .is_some_and(|job| job.direction == Direction::Upload && result.is_ok());
            let was_download = state
                .queue
                .job(id)
                .is_some_and(|job| job.direction == Direction::Download && result.is_ok());
            state.queue.ended(id, result);
            state.uploaded |= was_upload;
            state.downloaded |= was_download;
            // Once the last transfer is over, the folders show what was uploaded,
            // and the local pane what was downloaded.
            let mut refreshing = Vec::new();
            if state.uploaded && state.queue.is_idle() {
                state.uploaded = false;
                refreshing.push(refresh(state));
            }
            if state.downloaded && state.queue.is_idle() {
                state.downloaded = false;
                if let Some(other) = state.other.as_mut() {
                    refreshing.push(refresh(other).map(files_dual::wrap));
                }
            }
            refreshing.push(start_ready(state));
            Task::batch(refreshing)
        }
        Message::CancelPressed(id) => {
            state.queue.cancel(id);
            start_ready(state)
        }
        Message::RetryPressed(id) => {
            state.queue.retry(id);
            start_ready(state)
        }
        Message::ClearPressed => {
            state.queue.clear_finished();
            Task::none()
        }
        Message::ClosePressed => return (Task::none(), Some(Event::Close)),
        Message::ZoomToggled => {
            // Room for the columns comes with the zoom; a narrow pane has none to spare.
            state.zoomed = !state.zoomed;
            state.details = state.zoomed;
            Task::none()
        }
        Message::DetailsToggled => {
            state.details = !state.details;
            Task::none()
        }
        Message::ColumnPressed(column) => {
            state.column_drag = Some(crate::files_columns::Drag {
                column,
                last_x: None,
            });
            Task::none()
        }
        Message::ColumnMoved(x) => {
            crate::files_columns::pointer_moved(&mut state.columns, &mut state.column_drag, x);
            Task::none()
        }
        Message::ColumnReleased => {
            if state.column_drag.take().is_some() {
                state.columns.settle();
            }
            Task::none()
        }
        Message::Edge(edge) => {
            crate::side_pane::update(crate::side_pane::Pane::Files, &mut state.resizing, edge);
            Task::none()
        }
        Message::LocalToggled => files_dual::toggle(state),
        Message::Other(inner) => match state.other.as_mut() {
            Some(other) => update(other, *inner).0.map(files_dual::wrap),
            None => Task::none(),
        },
        Message::CopyToLocalPressed => files_dual::copy_to_local(state),
        Message::CopyToRemotePressed => files_dual::copy_to_remote(state),
    };
    (task, None)
}

/// A size the way people read it: `512 B`, `1.5 kB`, `20.0 MB`.
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["kB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

#[cfg(test)]
#[path = "files_pane_tests.rs"]
mod tests;
