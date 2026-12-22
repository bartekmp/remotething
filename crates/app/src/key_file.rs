//! Where an SSH private key is: a path typed with `~`, or the default key in `~/.ssh`.

use std::path::{Path, PathBuf};

/// Keys OpenSSH tries by default, in its order of preference.
const DEFAULT_NAMES: [&str; 3] = ["id_ed25519", "id_ecdsa", "id_rsa"];

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// The path with a leading `~` replaced by the home folder.
pub fn resolve(path: &Path) -> PathBuf {
    match (path.strip_prefix("~"), home()) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => path.to_path_buf(),
    }
}

/// The first default key that exists in the `.ssh` folder of `home`.
fn default_in(home: &Path) -> Option<PathBuf> {
    DEFAULT_NAMES
        .iter()
        .map(|name| home.join(".ssh").join(name))
        .find(|path| path.is_file())
}

/// The user's default key, when there is one.
pub fn default_key() -> Option<PathBuf> {
    default_in(&home()?)
}

#[cfg(test)]
#[path = "key_file_tests.rs"]
mod tests;
