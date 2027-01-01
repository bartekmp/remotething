//! Where a download lands. It is written to a hidden file beside its place and gets its name
//! only once it is complete, so a broken transfer never leaves half a file under the real
//! name, or harms the one that was there.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::i18n::fl;

/// A new hidden file name in the folder of `local`, which nobody can guess. The name of the
/// download is not in it: it could be too long with anything added.
pub(crate) fn part_beside(local: &Path) -> PathBuf {
    // Without random numbers the name is only less surprising: the file is still made new.
    let number = getrandom::u64().unwrap_or(u64::from(std::process::id()));
    local.with_file_name(format!(".remotething-{number:016x}.part"))
}

/// Whether the name is in use, also by a link that leads nowhere.
pub(crate) fn is_taken(local: &Path) -> bool {
    local.symlink_metadata().is_ok()
}

/// Makes the folder and an empty hidden file that only the user can read. With `resume`, a
/// hidden file that is there is kept. Returns whether there is one to carry on from.
pub(crate) async fn prepare(part: &Path, resume: bool) -> Result<bool, String> {
    if let Some(folder) = part.parent() {
        tokio::fs::create_dir_all(folder)
            .await
            .map_err(|error| cannot_save(folder, &error))?;
    }
    // A link in its place is not followed, it goes away.
    let is_file = tokio::fs::symlink_metadata(part)
        .await
        .is_ok_and(|found| found.is_file());
    if resume && is_file {
        return Ok(true);
    }
    match tokio::fs::remove_file(part).await {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            return Err(cannot_save(part, &error));
        }
        _ => {}
    }
    let mut options = tokio::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    options
        .open(part)
        .await
        .map_err(|error| cannot_save(part, &error))?;
    Ok(false)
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
    let Ok(old) = local.symlink_metadata() else {
        return move_to_free_name(part, local);
    };
    // The new file is as private as the one it replaces.
    if old.is_file() {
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
    let claimed = match std::fs::File::create_new(local) {
        Ok(claimed) => claimed,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            let file = local.display().to_string();
            return Err(fl!("files-download-taken", file = file));
        }
        Err(error) => return Err(cannot_save(local, &error)),
    };
    // The download was private until now. It gets what any new file here gets.
    let usual = claimed.metadata();
    drop(claimed);
    usual
        .and_then(|usual| std::fs::set_permissions(part, plain_permissions(&usual)))
        .and_then(|()| std::fs::rename(part, local))
        .map_err(|error| {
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
