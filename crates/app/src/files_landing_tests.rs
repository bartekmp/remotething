//! Tests of `files_landing.rs`.

use std::fs;

use super::*;

/// A folder with a complete hidden download and the place it goes to.
fn downloaded() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let local = directory.path().join("notes.txt");
    let part = part_beside(&local);
    fs::write(&part, "new").unwrap();
    (directory, part, local)
}

fn names_in(directory: &tempfile::TempDir) -> Vec<String> {
    fs::read_dir(directory.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

#[tokio::test]
async fn a_complete_download_gets_its_name_and_leaves_nothing_hidden() {
    let (directory, part, local) = downloaded();

    land(&part, &local, false).await.unwrap();

    assert_eq!(fs::read_to_string(&local).unwrap(), "new");
    assert_eq!(names_in(&directory), ["notes.txt"]);
}

#[tokio::test]
async fn a_file_that_appeared_meanwhile_is_only_replaced_when_asked() {
    let (_directory, part, local) = downloaded();
    fs::write(&local, "mine").unwrap();

    let refused = land(&part, &local, false).await.unwrap_err();
    assert!(refused.contains("notes.txt"));
    assert_eq!(fs::read_to_string(&local).unwrap(), "mine");

    land(&part, &local, true).await.unwrap();
    assert_eq!(fs::read_to_string(&local).unwrap(), "new");
}

#[tokio::test]
async fn a_folder_with_the_name_is_never_replaced() {
    let (_directory, part, local) = downloaded();
    fs::create_dir(&local).unwrap();
    fs::write(local.join("inside"), "mine").unwrap();

    assert!(land(&part, &local, true).await.is_err());

    assert!(local.join("inside").exists());
}

#[cfg(unix)]
#[tokio::test]
async fn nothing_is_written_through_a_link() {
    let (directory, part, local) = downloaded();
    let elsewhere = directory.path().join("elsewhere");
    std::os::unix::fs::symlink(&elsewhere, &local).unwrap();
    assert!(is_taken(&local), "also when it leads nowhere");

    assert!(land(&part, &local, false).await.is_err());
    land(&part, &local, true).await.unwrap();
    assert!(!elsewhere.exists());

    let part = part_beside(&local);
    std::os::unix::fs::symlink(&elsewhere, &part).unwrap();
    for resume in [true, false] {
        assert!(!prepare(&part, resume).await.unwrap());
        assert!(part.symlink_metadata().unwrap().is_file());
        fs::remove_file(&part).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &part).unwrap();
    }
    assert!(!elsewhere.exists());
}

#[cfg(unix)]
#[tokio::test]
async fn a_download_is_private_until_it_gets_its_name() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let directory = tempfile::tempdir().unwrap();
    let usual = directory.path().join("usual");
    fs::write(&usual, "").unwrap();
    for replace in [false, true] {
        let local = directory.path().join(format!("new-{replace}"));
        let part = part_beside(&local);

        prepare(&part, false).await.unwrap();
        assert_eq!(mode(&part), 0o600);
        land(&part, &local, replace).await.unwrap();

        assert_eq!(mode(&local), mode(&usual));
    }
}

#[tokio::test]
async fn a_retry_carries_on_from_what_is_there() {
    let (_directory, part, _local) = downloaded();

    assert!(prepare(&part, true).await.unwrap());
    assert_eq!(fs::read_to_string(&part).unwrap(), "new");

    assert!(!prepare(&part, false).await.unwrap());
    assert_eq!(fs::read_to_string(&part).unwrap(), "");
}

#[cfg(unix)]
#[tokio::test]
async fn a_replaced_private_file_stays_private() {
    use std::os::unix::fs::PermissionsExt;
    let (_directory, part, local) = downloaded();
    fs::write(&local, "mine").unwrap();
    fs::set_permissions(&local, fs::Permissions::from_mode(0o4600)).unwrap();

    land(&part, &local, true).await.unwrap();

    let mode = fs::metadata(&local).unwrap().permissions().mode();
    assert_eq!(mode & 0o7777, 0o600);
}
