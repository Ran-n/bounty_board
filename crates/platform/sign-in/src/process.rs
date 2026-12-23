/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.252472
+ Revised: 	2026/12/22 12:14:02.410565
*/

//! A web window in a child process of the app (the Python `adapters/windows/window_process.py`), shared by the TCG+
//! window and the hidden page reader.
//!
//! The browser engine (WebView2 through `wry`) needs a thread with a message loop of its own, and a crash of it must
//! not take the app down, so each window runs in a child process (`bounty-board.exe sign-in`, `… read-page`). The
//! window's settings go to it as one JSON line on its standard input (never on its command line, which other
//! programs can read: a visit carries the player's token); it answers with one JSON object on a line of its standard
//! output. Lines that are not a JSON object, or over the size limit, are logged and passed over ([`listen`]). The
//! child's own log lines go to its standard error, which is a log file of its own, moved aside to `<name>.1` once
//! it reaches [`MAX_LOG_BYTES`] so it can't grow without end.
//!
//! The pipes are the app's own, so no other program can answer in the window's place: the Python app's one-time
//! secret on its local port has no counterpart here.

mod messages;
mod system;

pub(crate) use messages::json_kind;
pub use messages::{MAX_MESSAGE, Message, read_messages};
#[cfg(test)]
pub(crate) use system::ended_outside_job;
pub use system::{SystemChild, SystemSpawner};
#[cfg(all(test, windows))]
pub(crate) use system::{command_of, started, succeeded};

use crate::TARGET;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Size at which a window's log file is moved aside when the next window starts.
pub const MAX_LOG_BYTES: u64 = 1_000_000;
/// How long an answer written just before the window ended may take to come through.
pub const EXIT_DRAIN: Duration = Duration::from_millis(500);
/// How long a window that was ended may take to go.
pub const KILL_WAIT: Duration = Duration::from_secs(5);

/// A window's child process, as the app sees it.
pub trait WindowChild: Send {
    /// Its standard input, once (the settings go there).
    fn take_input(&mut self) -> Option<Box<dyn Write + Send>>;

    /// Its standard output, once (the answer comes from there).
    fn take_output(&mut self) -> Option<Box<dyn Read + Send>>;

    /// Its exit code once it has ended.
    fn poll(&mut self) -> io::Result<Option<i32>>;

    /// Its exit code, waiting at most `timeout` for it to end; `None` when it hasn't.
    fn wait_for(&mut self, timeout: Duration) -> io::Result<Option<i32>>;

    fn kill(&mut self) -> io::Result<()>;
}

/// Starts a window's child process: `command` (program, then arguments), its standard error going to `log`.
pub trait Spawner: Send + Sync {
    fn spawn(&self, command: &[String], log: File) -> io::Result<Box<dyn WindowChild>>;
}

/// The child process of the open window, shared with the thread that closes it.
pub type Shared = Arc<Mutex<Option<Box<dyn WindowChild>>>>;

pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A window's log file, and the size at which it is moved aside when the next window starts.
#[derive(Debug, Clone, Copy)]
pub struct WindowLog<'a> {
    pub path: &'a Path,
    pub limit: u64,
}

impl<'a> WindowLog<'a> {
    /// The log at `path`, moved aside at [`MAX_LOG_BYTES`].
    pub fn new(path: &'a Path) -> Self {
        Self {
            path,
            limit: MAX_LOG_BYTES,
        }
    }
}

/// Starts the window with `config` on its standard input, its log going to `log` (moved aside first when full).
pub fn start(
    spawner: &dyn Spawner,
    command: &[String],
    config: &serde_json::Value,
    log: WindowLog<'_>,
) -> io::Result<Box<dyn WindowChild>> {
    // a bare file name has an empty folder, which needs no making
    std::fs::create_dir_all(log.path.parent().unwrap_or(Path::new("")))?;
    rotate(log.path, log.limit);
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log.path)?;
    let mut child = spawner.spawn(command, log)?;
    let mut line = config.to_string();
    line.push('\n');
    let sent = match child.take_input() {
        Some(mut input) => input
            .write_all(line.as_bytes())
            .and_then(|()| input.flush()),
        None => Err(io::Error::other("the window has no input")),
    };
    if let Err(error) = sent {
        if let Err(kill) = child.kill() {
            tracing::error!(target: TARGET, "could not end a window that took no settings: {kill}");
        }
        return Err(error);
    }
    Ok(child)
}

/// Moves a full `log_file` to `<name>.1` (replacing the older one); a file that can't move is appended to.
pub fn rotate(log_file: &Path, limit: u64) {
    let size = match std::fs::metadata(log_file) {
        Ok(meta) => meta.len(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return,
        Err(error) => {
            tracing::warn!(target: TARGET, "could not read the size of the window log {}: {error}", file_name(log_file));
            return;
        }
    };
    if size < limit {
        return;
    }
    let mut aside = log_file.as_os_str().to_owned();
    aside.push(".1");
    if let Err(error) = std::fs::rename(log_file, &aside) {
        tracing::warn!(target: TARGET, "could not move the full window log {} aside, appending to it: {error}", file_name(log_file));
    }
}

pub(crate) fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// What [`listen`] got: the window's message, or the exit code of a window that ended without one.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Message(Message),
    Exited(i32),
}

/// How often [`listen`] looks at the window, and when it stops looking.
pub struct Listen<'a> {
    pub poll: Duration,
    pub stop: &'a dyn Fn() -> bool,
    pub what: &'a str,
}

/// The window's first message; its exit code once it ends without one; `None` once `stop` says so.
pub fn listen(child: &Shared, messages: &Receiver<Message>, how: &Listen<'_>) -> Option<Outcome> {
    while !(how.stop)() {
        if let Some(code) = exit_code(child, how.what) {
            // the window may have answered just before it ended: read what is on its way first
            let message = messages.recv_timeout(EXIT_DRAIN).ok();
            if (how.stop)() {
                return None;
            }
            return Some(message.map_or(Outcome::Exited(code), Outcome::Message));
        }
        match messages.recv_timeout(how.poll) {
            Ok(message) => return Some(Outcome::Message(message)),
            Err(RecvTimeoutError::Timeout) => {}
            // its output closed: only its exit is left to see
            Err(RecvTimeoutError::Disconnected) => std::thread::sleep(how.poll),
        }
    }
    None
}

fn exit_code(child: &Shared, what: &str) -> Option<i32> {
    let mut child = locked(child);
    let Some(process) = child.as_mut() else {
        return Some(-1);
    };
    match process.poll() {
        Ok(code) => code,
        Err(error) => {
            tracing::error!(target: TARGET, "could not see whether the {what} is still open: {error}");
            None
        }
    }
}

/// Gives the window `grace` to close by itself, then ends it.
pub fn end(child: &mut dyn WindowChild, grace: Duration, what: &str) {
    match child.wait_for(grace) {
        Ok(Some(_)) => return,
        Ok(None) => {}
        Err(error) => {
            tracing::warn!(target: TARGET, "could not wait for the {what} to close: {error}");
        }
    }
    let ended = child
        .kill()
        .and_then(|()| match child.wait_for(KILL_WAIT)? {
            Some(_) => Ok(()),
            None => Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!("still running after {} s", KILL_WAIT.as_secs()),
            )),
        });
    if let Err(error) = ended {
        tracing::error!(target: TARGET, "could not end the {what}: {error}");
    }
}

/// Starts the thread that reads the window's answers from `output` into the channel it returns.
pub fn reader(
    output: Box<dyn Read + Send>,
    what: &str,
    limit: usize,
) -> io::Result<Receiver<Message>> {
    let (send, receive) = std::sync::mpsc::channel();
    let what = what.to_owned();
    // the thread logs where the thread that started it logs
    let dispatch = tracing::dispatcher::get_default(Clone::clone);
    std::thread::Builder::new()
        .name("bounty-board-window-reader".to_owned())
        .spawn(move || {
            tracing::dispatcher::with_default(&dispatch, || {
                read_messages(output, &what, limit, &send)
            });
        })?;
    Ok(receive)
}
