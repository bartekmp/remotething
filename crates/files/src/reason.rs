//! Turns what a server or the operating system said into a reason a person can act on.
//!
//! Every protocol words the same few problems its own way: SFTP says "Permission denied:
//! Permission denied", SMB "STATUS_ACCESS_DENIED" and NFS "NFS3ERR_ACCES".

/// Words that give a problem away, in lower case, and how the problem is explained.
/// The first line that matches wins.
const REASONS: &[(&[&str], &str)] = &[
    (
        &[
            "permission denied",
            "access denied",
            "access is denied",
            "not permitted",
            "nfs3err acces",
            "nfs3err perm",
        ],
        "you do not have permission for this",
    ),
    (
        &["not empty", "nfs3err notempty"],
        "the folder is not empty",
    ),
    (
        &["read-only", "write protected", "nfs3err rofs"],
        "the disk is read-only",
    ),
    (
        &["no space left", "disk full", "nfs3err nospc"],
        "the disk is full",
    ),
    (&["quota", "nfs3err dquot"], "the disk quota is used up"),
    (
        &[
            "already exists",
            "file exists",
            "name collision",
            "nfs3err exist",
        ],
        "the name is already taken",
    ),
    (
        &[
            "no such file",
            "no such folder",
            "no such directory",
            "cannot find the",
            "object name not found",
            "object path not found",
            "nfs3err noent",
            "nfs3err stale",
        ],
        "there is no such file or folder",
    ),
    (
        &["resource busy", "text file busy", "sharing violation"],
        "it is in use",
    ),
    (
        &["timed out", "timeout"],
        "the server did not answer in time",
    ),
    (
        &[
            "connection lost",
            "no connection",
            "connection reset",
            "broken pipe",
            "session closed",
            "disconnected from server",
        ],
        "the connection to the server was lost",
    ),
    (
        &["operation unsupported", "not supported", "nfs3err notsupp"],
        "the server does not support this",
    ),
];

/// What is shown when the server only says that it failed.
const NO_REASON: &str = "the server refused and gave no reason. You may not have permission, \
                         or the disk may be read-only";

/// The reason to show for `said`, which was about `path`. What is not recognised stays as it is.
pub(crate) fn explain(path: &str, said: &str) -> String {
    // Some servers repeat the path, and its name must not be taken for a reason.
    let words = said.replace(path, "").to_lowercase().replace('_', " ");
    for (signs, reason) in REASONS {
        if signs.iter().any(|sign| words.contains(sign)) {
            return (*reason).to_string();
        }
    }
    // SFTP puts its catch-all code before the server's own words, which may be just as empty.
    let own_words = said.strip_prefix("Failure:").unwrap_or(said).trim();
    if own_words.is_empty() || own_words.eq_ignore_ascii_case("failure") {
        return NO_REASON.to_string();
    }
    own_words.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_protocol_gets_the_same_words_for_a_missing_permission() {
        for said in [
            "Permission denied: Permission denied",
            "Permission denied (os error 13)",
            "Access is denied. (os error 5)",
            "rm: cannot remove '/etc/hosts': Permission denied",
            "[550] 550 Permission denied.",
            "Protocol error: STATUS_ACCESS_DENIED during Create",
            "NFS3ERR_ACCES",
        ] {
            assert_eq!(
                explain("/etc/hosts", said),
                "you do not have permission for this",
                "{said}"
            );
        }
    }

    #[test]
    fn other_common_problems_are_told_apart() {
        for (said, reason) in [
            ("Failure: Directory not empty", "the folder is not empty"),
            ("NFS3ERR_NOTEMPTY", "the folder is not empty"),
            (
                "Read-only file system (os error 30)",
                "the disk is read-only",
            ),
            ("No space left on device (os error 28)", "the disk is full"),
            ("File exists (os error 17)", "the name is already taken"),
            (
                "No such file: No such file",
                "there is no such file or folder",
            ),
            ("Timeout", "the server did not answer in time"),
        ] {
            assert_eq!(explain("/srv/a", said), reason, "{said}");
        }
    }

    #[test]
    fn a_failure_without_a_reason_says_what_to_check() {
        for said in ["Failure: Failure", "Failure: ", "Failure"] {
            assert_eq!(explain("/srv/a", said), NO_REASON, "{said}");
        }
    }

    #[test]
    fn unknown_words_of_the_server_are_kept() {
        assert_eq!(explain("/a", "Failure: ask the admin"), "ask the admin");
        assert_eq!(explain("/a", "strange thing"), "strange thing");
    }

    #[test]
    fn the_name_of_the_file_is_not_a_reason() {
        assert_eq!(
            explain("/srv/timeout.txt", "rm: /srv/timeout.txt: strange thing"),
            "rm: /srv/timeout.txt: strange thing"
        );
    }
}
