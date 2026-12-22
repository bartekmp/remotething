//! Tests of `key_file.rs`.

use super::*;

#[test]
fn a_path_without_a_tilde_is_kept() {
    assert_eq!(resolve(Path::new("/keys/a")), PathBuf::from("/keys/a"));
    assert_eq!(resolve(Path::new("keys/a")), PathBuf::from("keys/a"));
}

#[test]
fn a_leading_tilde_is_the_home_folder() {
    let resolved = resolve(Path::new("~/.ssh/id_ops"));

    assert!(!resolved.starts_with("~"));
    assert!(resolved.ends_with(".ssh/id_ops"));
}

#[test]
fn the_default_key_is_the_first_one_that_exists() {
    let home = tempfile::tempdir().unwrap();
    let ssh = home.path().join(".ssh");
    std::fs::create_dir(&ssh).unwrap();
    assert_eq!(default_in(home.path()), None);

    std::fs::write(ssh.join("id_rsa"), "k").unwrap();
    assert_eq!(default_in(home.path()), Some(ssh.join("id_rsa")));

    std::fs::write(ssh.join("id_ed25519"), "k").unwrap();
    assert_eq!(default_in(home.path()), Some(ssh.join("id_ed25519")));
}
