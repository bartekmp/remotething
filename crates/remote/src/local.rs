//! A program on this machine, such as `wsl.exe -d Ubuntu`, in a pseudo-terminal.
//!
//! It speaks the events of an SSH shell, so a terminal tab treats both alike.
//! On Windows the pseudo-terminal is ConPTY, the one Windows Terminal uses.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use tokio::sync::mpsc;

use crate::ssh::{ShellEvent, ShellInput, TerminalSize};

/// How many events or inputs may wait before the sender is slowed down.
const QUEUE: usize = 64;
/// How much output is read at a time.
const READ_SIZE: usize = 16 * 1024;
/// How often to look which program is in front.
#[cfg(target_os = "linux")]
const FOREGROUND_CHECK: std::time::Duration = std::time::Duration::from_millis(500);

/// A running program.
pub struct LocalShell {
    /// Output and the end of the program, in order.
    pub events: mpsc::Receiver<ShellEvent>,
    /// Typed bytes and resizes. Dropping it ends the program.
    pub input: mpsc::Sender<ShellInput>,
}

/// The pseudo-terminal, which is let go of when the program ends so the reader sees the end.
type SharedMaster = Arc<Mutex<Option<Box<dyn MasterPty + Send>>>>;

fn size_of(size: TerminalSize) -> PtySize {
    PtySize {
        rows: size.lines,
        cols: size.columns,
        pixel_width: 0,
        pixel_height: 0,
    }
}

/// What to start, and where.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Launch {
    /// The program, found on the search path when it has no folder.
    pub program: String,
    /// What it is started with.
    pub arguments: Vec<String>,
    /// The folder it starts in. `None` is the folder of this app.
    pub directory: Option<PathBuf>,
    /// Variables set on top of the ones this app has.
    pub environment: Vec<(String, String)>,
}

/// Starts `program` with `arguments` in a terminal of `size`.
pub fn open(program: &str, arguments: &[String], size: TerminalSize) -> Result<LocalShell, String> {
    open_with(
        &Launch {
            program: program.to_string(),
            arguments: arguments.to_vec(),
            ..Launch::default()
        },
        size,
    )
}

/// Starts a program as `launch` says, in a terminal of `size`.
pub fn open_with(launch: &Launch, size: TerminalSize) -> Result<LocalShell, String> {
    let program = launch.program.as_str();
    // A missing folder would otherwise show up as a shell that ends at once.
    if let Some(directory) = &launch.directory
        && !directory.is_dir()
    {
        return Err(format!("{}: not a folder", directory.display()));
    }
    let pair = native_pty_system()
        .openpty(size_of(size))
        .map_err(|error| error.to_string())?;
    let mut command = CommandBuilder::new(program);
    command.args(&launch.arguments);
    command.env("TERM", "xterm-256color");
    for (name, value) in &launch.environment {
        command.env(name, value);
    }
    if let Some(directory) = &launch.directory {
        command.cwd(directory);
    }
    let mut child = pair
        .slave
        .spawn_command(command)
        .map_err(|error| format!("{program}: {error}"))?;
    // Only the program holds the other end now, so the reader sees the end when it exits.
    drop(pair.slave);
    let mut reader = pair
        .master
        .try_clone_reader()
        .map_err(|error| error.to_string())?;
    let mut writer = pair
        .master
        .take_writer()
        .map_err(|error| error.to_string())?;
    let mut killer = child.clone_killer();
    let master: SharedMaster = Arc::new(Mutex::new(Some(pair.master)));

    let (events_tx, events) = mpsc::channel(QUEUE);
    let (input, mut input_rx) = mpsc::channel(QUEUE);

    // What the program prints.
    let output_tx = events_tx.clone();
    let reading = std::thread::spawn(move || {
        let mut buffer = vec![0u8; READ_SIZE];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(read) => {
                    let chunk = buffer[..read].to_vec();
                    if output_tx.blocking_send(ShellEvent::Output(chunk)).is_err() {
                        break;
                    }
                }
            }
        }
    });

    // What the program is typed, and the size of the terminal. When the other end of the
    // channel is dropped the program is stopped.
    let resizing = Arc::clone(&master);
    std::thread::spawn(move || {
        while let Some(input) = input_rx.blocking_recv() {
            let done = match input {
                ShellInput::Data(bytes) => writer.write_all(&bytes).and_then(|()| writer.flush()),
                ShellInput::Resize(size) => {
                    resize(&resizing, size);
                    Ok(())
                }
            };
            if done.is_err() {
                break;
            }
        }
        let _ = killer.kill();
    });

    #[cfg(target_os = "linux")]
    watch_foreground(Arc::clone(&master), events_tx.clone());

    // The end of the program: its output is finished first, then the end is reported.
    std::thread::spawn(move || {
        let status = child.wait().ok().map(|status| status.exit_code());
        // Some systems keep the reader waiting until the terminal is let go of.
        if let Ok(mut held) = master.lock() {
            held.take();
        }
        let _ = reading.join();
        let _ = events_tx.blocking_send(ShellEvent::Closed(status));
    });

    Ok(LocalShell { events, input })
}

/// Reports the program in front whenever it changes, until the terminal is let go of.
#[cfg(target_os = "linux")]
fn watch_foreground(master: SharedMaster, events: mpsc::Sender<ShellEvent>) {
    std::thread::spawn(move || {
        let mut reported = String::new();
        loop {
            std::thread::sleep(FOREGROUND_CHECK);
            let leader = match master.lock() {
                Ok(held) => match held.as_ref() {
                    Some(master) => master.process_group_leader(),
                    None => break,
                },
                Err(_) => break,
            };
            // The program may end between the two looks.
            let Some(name) = leader
                .and_then(|id| std::fs::read(format!("/proc/{id}/comm")).ok())
                .map(|name| String::from_utf8_lossy(&name).trim().to_string())
            else {
                continue;
            };
            if name != reported {
                reported.clone_from(&name);
                if events.blocking_send(ShellEvent::Foreground(name)).is_err() {
                    break;
                }
            }
        }
    });
}

fn resize(master: &SharedMaster, size: TerminalSize) {
    if let Ok(held) = master.lock()
        && let Some(master) = held.as_ref()
    {
        let _ = master.resize(size_of(size));
    }
}

#[cfg(test)]
#[path = "local_tests.rs"]
mod tests;
