//! The folder of the shell, asked from a real OpenSSH server started here on a free port.
//! Skipped when `sshd` or `ssh-keygen` is not installed; the part with tmux also without tmux.
#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use remotething_remote::ssh::{Auth, Endpoint, Error, Shell, ShellInput, TerminalSize, open_shell};
use remotething_secrets::KnownHosts;

const SSHD: &str = "/usr/sbin/sshd";

fn is_installed(program: &str) -> bool {
    Command::new(program)
        .arg("-V")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

fn new_key(directory: &Path, name: &str) {
    let status = Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-f", name])
        .current_dir(directory)
        .status()
        .unwrap();
    assert!(status.success());
}

fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

/// The server, and the tmux that shells on it start. Both are stopped with it.
struct Server {
    sshd: Child,
    directory: tempfile::TempDir,
    port: u16,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = Command::new("tmux")
            .arg("kill-server")
            .env_remove("TMUX")
            .env("TMUX_TMPDIR", self.directory.path())
            .stderr(Stdio::null())
            .status();
        let _ = self.sshd.kill();
        let _ = self.sshd.wait();
    }
}

fn serve() -> Server {
    let directory = tempfile::tempdir().unwrap();
    let port = free_port();
    new_key(directory.path(), "host");
    new_key(directory.path(), "user");
    let d = directory.path().display();
    let config = format!(
        "Port {port}\nListenAddress 127.0.0.1\nHostKey {d}/host\nAuthorizedKeysFile {d}/user.pub\n\
         PidFile none\nPasswordAuthentication no\nUsePAM no\nStrictModes no\nSetEnv TMUX_TMPDIR={d}\n"
    );
    let config_file = directory.path().join("sshd_config");
    std::fs::write(&config_file, config).unwrap();
    let sshd = Command::new(SSHD)
        .args(["-D", "-e", "-f"])
        .arg(&config_file)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    Server {
        sshd,
        directory,
        port,
    }
}

async fn connect(server: &Server) -> Shell {
    let endpoint = Endpoint {
        host: "127.0.0.1".to_string(),
        port: server.port,
    };
    let user = Command::new("id").arg("-un").output().unwrap().stdout;
    let auth = Auth::KeyFile {
        username: String::from_utf8(user).unwrap().trim().to_string(),
        path: server.directory.path().join("user"),
        passphrase: None,
    };
    // `load` starts empty when there is no file yet.
    let mut known = KnownHosts::load(&server.directory.path().join("known_hosts.toml")).unwrap();
    let host_key = std::fs::read_to_string(server.directory.path().join("host.pub")).unwrap();
    let key: Vec<&str> = host_key.split_whitespace().take(2).collect();
    known
        .trust(&endpoint.host, endpoint.port, &key.join(" "))
        .unwrap();
    let size = TerminalSize {
        columns: 80,
        lines: 24,
    };
    // The server needs a moment to listen.
    for _ in 0..50 {
        match open_shell(&endpoint, &auth, known.clone(), size).await {
            Ok(mut shell) => {
                // What the shell prints must be read, or it stops.
                let (_, unused) = tokio::sync::mpsc::channel(1);
                let mut events = std::mem::replace(&mut shell.events, unused);
                tokio::spawn(async move { while events.recv().await.is_some() {} });
                return shell;
            }
            Err(Error::Unreachable { .. }) => tokio::time::sleep(Duration::from_millis(100)).await,
            Err(error) => panic!("cannot connect: {error}"),
        }
    }
    panic!("the server never listened");
}

async fn type_line(shell: &Shell, line: &str) {
    let bytes = format!("{line}\n").into_bytes();
    shell.input.send(ShellInput::Data(bytes)).await.unwrap();
}

/// Waits until the shell is said to be in `wanted`, as it needs a moment to get there.
async fn expect_folder(shell: &Shell, wanted: &Path) {
    let wanted = wanted.to_str().unwrap();
    let mut last = None;
    for _ in 0..50 {
        last = shell.connection.shell_folder().await;
        if last.as_deref() == Some(wanted) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("expected {wanted}, the last answer was {last:?}");
}

#[tokio::test]
async fn the_folder_of_the_shell_is_found_also_inside_tmux() {
    if !Path::new(SSHD).exists() || !is_installed("ssh-keygen") {
        eprintln!("skipped: sshd or ssh-keygen is not installed");
        return;
    }
    let server = serve();
    let base = server.directory.path().canonicalize().unwrap();
    let plain_folder = base.join("my files");
    let tmux_folder = base.join("in tmux");
    std::fs::create_dir(&plain_folder).unwrap();
    std::fs::create_dir(&tmux_folder).unwrap();

    let plain = connect(&server).await;
    type_line(&plain, &format!("cd '{}'", plain_folder.display())).await;
    expect_folder(&plain, &plain_folder).await;

    if !is_installed("tmux") {
        eprintln!("skipped the part with tmux: it is not installed");
        return;
    }
    let in_tmux = connect(&server).await;
    type_line(&in_tmux, "tmux -f /dev/null new").await;
    // Typed early it may reach the outer shell, so it waits until tmux has a client.
    for _ in 0..50 {
        let clients = Command::new("tmux")
            .arg("list-clients")
            .env_remove("TMUX")
            .env("TMUX_TMPDIR", &base)
            .output()
            .unwrap();
        if !clients.stdout.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    type_line(&in_tmux, &format!("cd '{}'", tmux_folder.display())).await;
    expect_folder(&in_tmux, &tmux_folder).await;
    // The tmux of one connection does not answer for the shell of another.
    expect_folder(&plain, &plain_folder).await;
}
