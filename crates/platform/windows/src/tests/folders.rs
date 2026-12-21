/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:45.794856
+ Revised: 	2026/12/21 14:16:45.794856
*/

//! Showing the app's folders in Explorer (`ui/views/settings/place_system.py`'s `_open_in_explorer`): the shell is
//! asked for the folder, and its refusal comes back as Windows' own error, logged. Opening a folder that exists shows
//! an Explorer window, which takes the keyboard: that case is in no default run.

use crate::folders::{ExplorerFolders, Shell, shell_outcome};
use bounty_board_core::failures::os_failure_text;
use bounty_board_core::log_capture::logs_at;
use bounty_board_settings::ports::FolderOpener;
use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

/// Notes what it was asked to open, and answers `answer`.
struct NotedShell {
    asked: Mutex<Vec<PathBuf>>,
    answer: fn() -> io::Result<()>,
}

impl Shell for NotedShell {
    fn open(&self, path: &Path) -> io::Result<()> {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.push(path.to_owned());
        (self.answer)()
    }
}

fn noted(answer: fn() -> io::Result<()>) -> Arc<NotedShell> {
    Arc::new(NotedShell {
        asked: Mutex::new(Vec::new()),
        answer,
    })
}

#[test]
fn unit_the_folder_is_handed_to_the_shell_as_it_is() {
    let shell = noted(|| Ok(()));
    let folders = ExplorerFolders::new(shell.clone());
    let folder = Path::new(r"D:\Bounty Board demo\logs");
    folders.open(folder).expect("opened");
    let asked = shell.asked.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(*asked, [folder.to_owned()]);
}

#[test]
fn unit_a_refusal_is_windows_own_error_and_logged() {
    let folders = ExplorerFolders::new(noted(|| Err(io::Error::from_raw_os_error(5))));
    let (opened, log) = logs_at(tracing::Level::ERROR, || {
        folders.open(Path::new(r"D:\locked"))
    });
    let error = opened.expect_err("refused");
    assert_eq!(error.raw_os_error(), Some(5));
    assert_eq!(
        os_failure_text(&error),
        os_failure_text(&io::Error::from_raw_os_error(5))
    );
    assert!(
        log.contains(r"opening D:\locked in Explorer failed"),
        "{log}"
    );
}

#[test]
fn unit_the_shells_answer_is_read_as_os_startfile_reads_it() {
    let never = || -> io::Error { unreachable!("no error looked up") };
    assert!(shell_outcome(33, never).is_ok());
    for failed in [32, 2, 0] {
        let error = shell_outcome(failed, || io::Error::from_raw_os_error(3)).expect_err("failed");
        assert_eq!(error.raw_os_error(), Some(3));
    }
}

/// The real shell on a folder that isn't there: Windows says so, and shows nothing.
#[cfg(windows)]
#[test]
fn test_a_folder_that_is_gone_is_refused_by_windows() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let gone = scratch.path().join("gone");
    let error = ExplorerFolders::system()
        .open(&gone)
        .expect_err("not there");
    assert_eq!(error.kind(), io::ErrorKind::NotFound, "{error}");
}

/// The real shell on a folder that is there: an Explorer window opens (and takes the keyboard), so only on demand.
#[cfg(windows)]
#[test]
#[ignore = "desktop_real: opens an Explorer window, which takes the keyboard"]
fn desktop_real_a_folder_that_is_there_opens_in_explorer() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    ExplorerFolders::system()
        .open(scratch.path())
        .expect("opened");
}
