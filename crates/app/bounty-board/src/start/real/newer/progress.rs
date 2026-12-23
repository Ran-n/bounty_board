/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 20:18:13.121300
+ Revised: 	2026/12/22 20:18:13.121300
*/

//! How far the newer-data update's download is, shown while it runs: Windows' own progress dialog
//! ([`ProgressWindow`]), with Cancel.

#[cfg(windows)]
use bounty_board_windows::ProgressWindow;

/// Shows a download's progress; `Err` says why it couldn't be shown (the download runs on without it).
pub trait Progress {
    fn show(&self, title: &str) -> Result<Box<dyn Shown>, String>;
}

/// A progress shown, until dropped.
pub trait Shown {
    /// Shows `text`, the bar at `done` of `total` (unmoved while `total` is 0).
    fn set(&self, text: &str, done: u64, total: u64);
    /// Whether Cancel was pressed.
    fn cancelled(&self) -> bool;
}

/// Windows' progress dialog.
pub struct WindowsProgress;

#[cfg(windows)]
impl Progress for WindowsProgress {
    fn show(&self, title: &str) -> Result<Box<dyn Shown>, String> {
        ProgressWindow::show(title)
            .map(|window| Box::new(window) as Box<dyn Shown>)
            .map_err(|error| error.to_string())
    }
}

#[cfg(not(windows))]
impl Progress for WindowsProgress {
    fn show(&self, _title: &str) -> Result<Box<dyn Shown>, String> {
        Err("this system has no progress dialog".to_owned())
    }
}

#[cfg(windows)]
impl Shown for ProgressWindow {
    fn set(&self, text: &str, done: u64, total: u64) {
        Self::set(self, text, done, total);
    }

    fn cancelled(&self) -> bool {
        Self::cancelled(self)
    }
}
