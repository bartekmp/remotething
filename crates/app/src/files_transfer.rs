//! Runs one transfer of a file pane's queue and reports how it goes.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::Task;
use iced::futures::SinkExt;
use iced::task::Handle;
use remotething_files::{OnProgress, Progress, RemoteFs, Transferred};

use crate::files_landing;
use crate::files_pane::Message;
use crate::transfer_queue::{Direction, Job};

/// Progress is reported at most this often, so a fast link does not flood the window.
const REPORT_EVERY: Duration = Duration::from_millis(100);

/// Where a download goes.
struct Place {
    part: PathBuf,
    local: PathBuf,
    replace: bool,
}

/// Downloads to the hidden file, then gives it its name.
async fn download(
    files: &dyn RemoteFs,
    remote: &str,
    place: &Place,
    resume: bool,
    report: OnProgress<'_>,
) -> Result<Transferred, String> {
    let resume = files_landing::prepare(&place.part, resume).await?;
    let transferred = files
        .download_tracked(remote, &place.part, resume, report)
        .await
        .map_err(|error| error.to_string())?;
    files_landing::land(&place.part, &place.local, place.replace).await?;
    Ok(transferred)
}

/// Starts `job`. The returned handle stops it.
pub(crate) fn start(files: Arc<dyn RemoteFs>, job: &Job) -> (Task<Message>, Handle) {
    let id = job.id;
    let direction = job.direction;
    let local = job.local.clone();
    let remote = job.remote.clone();
    let resume = job.resume;
    let replace = job.replace;
    let part = job.part.clone();

    let messages = iced::stream::channel(16, async move |mut output| {
        let mut progress_output = output.clone();
        let mut last_report: Option<Instant> = None;
        let mut report = move |progress: Progress| {
            let due = last_report.is_none_or(|at| at.elapsed() >= REPORT_EVERY);
            // The end of the file is always reported by the result, so skipping a report is fine.
            if due
                && progress_output
                    .try_send(Message::TransferProgress(id, progress))
                    .is_ok()
            {
                last_report = Some(Instant::now());
            }
        };
        let result = match direction {
            Direction::Upload => files
                .upload_tracked(&local, &remote, resume, &mut report)
                .await
                .map_err(|error| error.to_string()),
            Direction::Download => {
                let place = Place {
                    part: part.unwrap_or_else(|| files_landing::part_beside(&local)),
                    local,
                    replace,
                };
                download(files.as_ref(), &remote, &place, resume, &mut report).await
            }
        };
        let _ = output.send(Message::TransferEnded(id, result)).await;
    });
    Task::run(messages, |message| message).abortable()
}

#[cfg(test)]
mod tests {
    use remotething_files::LocalFs;

    use super::*;
    use crate::transfer_queue::Queue;

    #[tokio::test]
    async fn a_failed_download_leaves_the_file_that_was_there_alone() {
        let directory = tempfile::tempdir().unwrap();
        let local = directory.path().join("notes.txt");
        std::fs::write(&local, "mine").unwrap();
        let place = Place {
            part: files_landing::part_beside(&local),
            local: local.clone(),
            replace: true,
        };
        let missing = directory.path().join("missing").display().to_string();

        let result = download(&LocalFs, &missing, &place, false, &mut |_| {}).await;

        assert!(result.is_err());
        assert_eq!(std::fs::read_to_string(&local).unwrap(), "mine");
    }

    #[tokio::test]
    async fn a_download_makes_the_missing_folders() {
        let directory = tempfile::tempdir().unwrap();
        let remote = directory.path().join("remote.txt");
        std::fs::write(&remote, "theirs").unwrap();
        let local = directory.path().join("a/b/notes.txt");
        let place = Place {
            part: files_landing::part_beside(&local),
            local: local.clone(),
            replace: false,
        };

        let remote = remote.display().to_string();
        let result = download(&LocalFs, &remote, &place, false, &mut |_| {}).await;

        assert_eq!(result.unwrap().bytes, 6);
        assert_eq!(std::fs::read_to_string(&local).unwrap(), "theirs");
    }

    #[test]
    fn forgetting_an_unfinished_download_removes_its_hidden_file() {
        let directory = tempfile::tempdir().unwrap();
        let mut queue = Queue::default();
        let local = directory.path().join("notes.txt");
        let id = queue.add(Direction::Download, local, "/srv/notes.txt".to_string());
        let part = queue.job(id).unwrap().part.clone().unwrap();
        std::fs::write(&part, "half").unwrap();

        queue.cancel(id);
        assert!(part.exists(), "kept for Retry");
        queue.clear_finished();

        assert!(!part.exists());
    }
}
