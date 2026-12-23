/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 20:18:13.378207
+ Revised: 	2026/12/23 18:39:11.536586
*/

//! Windows' own progress dialog (the shell's `IProgressDialog`): a title, a line of text, a bar and Cancel. The shell
//! draws it on a thread of its own; this module drives it from another (`bounty-board-progress`), which holds its COM
//! apartment, so the thread that reports the progress never draws nor touches COM. It needs no Common Controls 6
//! manifest, which the app doesn't carry.

use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError},
    },
    thread::JoinHandle,
    time::Duration,
};

/// The thread that drives the dialog.
pub const THREAD: &str = "bounty-board-progress";
/// How often the driving thread asks the dialog whether Cancel was pressed.
pub const POLL: Duration = Duration::from_millis(100);
/// `PROGDLG_NOMINIMIZE` (`PROGDLG_NORMAL` is 0): a dialog with Cancel and a bar, that stays in sight.
pub const FLAGS: u32 = 0x8;

/// What the driving thread is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// The line of text, and how far: `done` of `total` (no bar moves while `total` is 0).
    Line {
        text: String,
        done: u64,
        total: u64,
    },
    Close,
}

/// What drives the dialog on its thread: shows it titled `title`, tells `started` whether it could, then follows the
/// commands `heard` until told to close, setting `pressed` once Cancel is pressed (Windows' own, or the tests').
pub type Driver = fn(
    title: &str,
    started: &mpsc::Sender<io::Result<()>>,
    heard: &mpsc::Receiver<Command>,
    pressed: &AtomicBool,
);

/// A progress dialog in sight, until dropped.
pub struct ProgressWindow {
    commands: mpsc::Sender<Command>,
    cancelled: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl ProgressWindow {
    /// Shows Windows' dialog titled `title`; `Err` says why it couldn't be.
    pub fn show(title: &str) -> io::Result<Self> {
        Self::show_with(title, shown::drive)
    }

    /// Shows a dialog titled `title`, driven by `drive` on a thread of its own.
    pub fn show_with(title: &str, drive: Driver) -> io::Result<Self> {
        let (commands, heard) = mpsc::channel();
        let (started, start) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let (title, pressed) = (title.to_owned(), Arc::clone(&cancelled));
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        let thread = std::thread::Builder::new()
            .name(THREAD.to_owned())
            .spawn(move || {
                tracing::dispatcher::with_default(&dispatch, || {
                    drive(&title, &started, &heard, &pressed);
                });
            })?;
        match start.recv() {
            Ok(Ok(())) => Ok(Self {
                commands,
                cancelled,
                thread: Some(thread),
            }),
            Ok(Err(error)) => {
                joined(thread);
                Err(error)
            }
            Err(_) => {
                joined(thread);
                Err(io::Error::other("the progress dialog's thread ended"))
            }
        }
    }

    /// Shows `text`, the bar at `done` of `total` (unmoved while `total` is 0).
    pub fn set(&self, text: &str, done: u64, total: u64) {
        let line = Command::Line {
            text: text.to_owned(),
            done,
            total,
        };
        // A thread that ended has already logged why; the dialog is gone then, and nothing is left to show.
        let _gone = self.commands.send(line);
    }

    /// Whether Cancel was pressed.
    pub fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

impl Drop for ProgressWindow {
    fn drop(&mut self) {
        let _gone = self.commands.send(Command::Close);
        if let Some(thread) = self.thread.take() {
            joined(thread);
        }
    }
}

fn joined(thread: JoinHandle<()>) {
    if thread.join().is_err() {
        tracing::error!(target: "bounty_board::startup", "the progress dialog's thread ended on a panic");
    }
}

/// What the driving thread does with the commands it hears until it is told to close (or nobody is left to tell
/// it): `act` puts each line on the dialog, `cancelled` asks it whether Cancel was pressed, each [`POLL`].
pub fn follow(
    heard: &mpsc::Receiver<Command>,
    pressed: &AtomicBool,
    act: &mut dyn FnMut(&Command),
    cancelled: &dyn Fn() -> bool,
) {
    loop {
        match heard.recv_timeout(POLL) {
            Ok(Command::Close) | Err(RecvTimeoutError::Disconnected) => return,
            Ok(line) => act(&line),
            Err(RecvTimeoutError::Timeout) => {}
        }
        if cancelled() {
            pressed.store(true, Ordering::SeqCst);
        }
    }
}

#[cfg(windows)]
pub(crate) mod shown;

#[cfg(not(windows))]
mod shown {
    use super::Command;
    use std::{io, sync::atomic::AtomicBool, sync::mpsc};

    pub(super) fn drive(
        _title: &str,
        started: &mpsc::Sender<io::Result<()>>,
        _heard: &mpsc::Receiver<Command>,
        _pressed: &AtomicBool,
    ) {
        let unsupported = io::Error::new(io::ErrorKind::Unsupported, "no progress dialog here");
        let _gone = started.send(Err(unsupported));
    }
}
