//! Where a download lands. It is written to a hidden file beside its place and gets its name
//! only once it is complete, so a broken transfer never leaves half a file under the real
//! name, or harms the one that was there.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::i18n::fl;

/// A new hidden file name in the folder of `local`. The name of the download is not in it: it
/// could be too long with anything added.
pub(crate) fn part_beside(local: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let process = std::process::id();
    local.with_file_name(format!(".remotething-{process}-{number}.part"))
}

/// Whether the name is in use, also by a link that leads nowhere.
pub(crate) fn is_taken(local: &Path) -> bool {
    local.symlink_metadata().is_ok()
}

/// Gets the folder ready. A download that starts over does not write into what has the name of
/// its hidden file, which could be a link to somewhere else.
pub(crate) async fn prepare(part: &Path, resume: bool) -> Result<(), String> {
    if let Some(folder) = part.parent() {
        tokio::fs::create_dir_all(folder)
            .await
            .map_err(|error| cannot_save(folder, &error))?;
    }
    if resume {
        return Ok(());
    }
    match tokio::fs::remove_file(part).await {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(cannot_save(part, &error)),
        _ => Ok(()),
    }
}

/// Gives the complete download its name. Without `replace`, a file that has the name by now
/// stays as it is and the download fails.
pub(crate) async fn land(part: &Path, local: &Path, replace: bool) -> Result<(), String> {
    let (part, local) = (part.to_path_buf(), local.to_path_buf());
    // In one go on a thread of its own, so a cancel cannot stop it halfway.
    tokio::task::spawn_blocking(move || {
        if replace {
            move_over(&part, &local)
        } else {
            move_to_free_name(&part, &local)
        }
    })
    .await
    .map_err(|error| error.to_string())?
}

fn move_over(part: &Path, local: &Path) -> Result<(), String> {
    // The new file is as private as the one it replaces.
    if let Ok(old) = local.symlink_metadata()
        && old.is_file()
    {
        std::fs::set_permissions(part, plain_permissions(&old))
            .map_err(|error| cannot_save(local, &error))?;
    }
    std::fs::rename(part, local).map_err(|error| cannot_save(local, &error))
}

/// Who may read, write and run a file, without the bits that make it run as its owner.
fn plain_permissions(file: &std::fs::Metadata) -> std::fs::Permissions {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::Permissions::from_mode(file.permissions().mode() & 0o777)
    }
    #[cfg(not(unix))]
    file.permissions()
}

fn move_to_free_name(part: &Path, local: &Path) -> Result<(), String> {
    // Taking the name with an empty file fails when it is in use. A check followed by the rename
    // would leave a moment in between for another file to appear and be lost.
    match std::fs::File::create_new(local) {
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            let file = local.display().to_string();
            return Err(fl!("files-download-taken", file = file));
        }
        Err(error) => return Err(cannot_save(local, &error)),
    }
    std::fs::rename(part, local).map_err(|error| {
        let _ = std::fs::remove_file(local);
        cannot_save(local, &error)
    })
}

fn cannot_save(path: &Path, error: &std::io::Error) -> String {
    let file = path.display().to_string();
    fl!(
        "files-download-cannot-save",
        file = file,
        reason = error.to_string()
    )
}

#[cfg(test)]
#[path = "files_landing_tests.rs"]
mod tests;
