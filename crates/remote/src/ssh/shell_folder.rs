//! The folder the user's shell is in.
//!
//! SSH does not tell, so a command on the same connection looks it up. OpenSSH starts the shell
//! and that command from one process, so the shell is the sibling that has a terminal. Linux
//! shows its folder in `/proc`. For a shell that shows tmux, tmux tells the folder of the pane.

use std::time::Duration;

use super::Connection;

/// How long to wait for the answer. The files are shown without it after that.
const LIMIT: Duration = Duration::from_secs(3);

/// Prints the folder, or nothing. It is put in single quotes, so it must not have any.
const LOOK_UP: &str = r##"
read -r children < /proc/$PPID/task/$PPID/children
for child in $children; do
  terminal=$(readlink /proc/$child/fd/0)
  case $terminal in /dev/pts/*) ;; *) continue ;; esac
  folder=$(tmux list-clients -F "#{client_tty} #{pane_current_path}" |
    while read -r client pane; do
      [ "$client" = "$terminal" ] && printf "%s\n" "$pane"
    done)
  [ -n "$folder" ] || folder=$(readlink /proc/$child/cwd)
  [ -n "$folder" ] && printf "%s\n" "$folder" && exit
done"##;

impl Connection {
    /// The folder of the shell that runs on this connection. `None` when the server cannot
    /// tell: it is not Linux with OpenSSH, or it does not answer in time.
    pub async fn shell_folder(&self) -> Option<String> {
        // The login shell may be one with another syntax, such as fish.
        let command = format!("exec sh -c '{LOOK_UP}' 2>/dev/null");
        let output = tokio::time::timeout(LIMIT, self.exec(&command))
            .await
            .ok()?
            .ok()?;
        folder_in(&output.stdout)
    }
}

/// The folder in the output. A start-up file of the shell may have printed lines before it.
fn folder_in(output: &[u8]) -> Option<String> {
    let last = std::str::from_utf8(output).ok()?.lines().last()?;
    last.starts_with('/').then(|| last.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_is_the_last_line_and_must_be_a_full_path() {
        assert_eq!(
            folder_in(b"Welcome!\n/srv/my app\n").as_deref(),
            Some("/srv/my app")
        );
        assert_eq!(folder_in(b""), None);
        assert_eq!(folder_in(b"sh: not found\n"), None);
    }

    #[test]
    fn the_command_can_be_put_in_single_quotes() {
        assert!(!LOOK_UP.contains('\''));
    }
}
