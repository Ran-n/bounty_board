/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 20:18:13.486293
+ Revised: 	2026/12/23 18:39:13.253263
*/

//! The progress dialog's driving loop, on fakes of the dialog: every line put on it in order, Cancel heard, and the
//! loop ending when told to close or when nobody is left to tell it. The dialog itself is Windows' own window, never
//! shown by the tests.

use crate::progress::{Command, FLAGS, ProgressWindow, follow};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::{io, time::Duration};

fn line(text: &str, done: u64, total: u64) -> Command {
    Command::Line {
        text: text.to_owned(),
        done,
        total,
    }
}

#[test]
fn unit_every_line_is_put_on_the_dialog_until_it_is_told_to_close() {
    let (tell, heard) = mpsc::channel();
    for command in [
        line("Preparing 1.2.0…", 0, 0),
        line("Downloading 1.2.0… 40%", 40, 100),
    ] {
        tell.send(command).expect("heard");
    }
    tell.send(Command::Close).expect("heard");
    tell.send(line("never shown", 1, 1)).expect("heard");
    let (pressed, mut put) = (AtomicBool::new(false), Vec::new());
    follow(
        &heard,
        &pressed,
        &mut |command| put.push(command.clone()),
        &|| false,
    );
    assert_eq!(
        put,
        [
            line("Preparing 1.2.0…", 0, 0),
            line("Downloading 1.2.0… 40%", 40, 100)
        ]
    );
    assert!(!pressed.load(Ordering::SeqCst));
}

#[test]
fn unit_cancel_on_the_dialog_is_heard_and_the_loop_ends_when_nobody_is_left() {
    let (tell, heard) = mpsc::channel::<Command>();
    let pressed = AtomicBool::new(false);
    let asking = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        drop(tell);
    });
    follow(&heard, &pressed, &mut |_| {}, &|| true);
    asking.join().expect("told");
    assert!(pressed.load(Ordering::SeqCst), "Cancel was heard");
}

#[cfg(windows)]
#[test]
fn unit_the_dialog_has_cancel_a_bar_and_cannot_be_minimised() {
    use windows::Win32::UI::Shell::{
        PROGDLG_MARQUEEPROGRESS, PROGDLG_MODAL, PROGDLG_NOCANCEL, PROGDLG_NOMINIMIZE,
        PROGDLG_NOPROGRESSBAR,
    };
    assert_eq!(FLAGS & PROGDLG_NOMINIMIZE, PROGDLG_NOMINIMIZE);
    assert_eq!(
        FLAGS & PROGDLG_MODAL,
        0,
        "no window to be modal to: none is open yet"
    );
    assert_eq!(FLAGS & PROGDLG_NOCANCEL, 0, "Cancel is there");
    assert_eq!(
        FLAGS & (PROGDLG_NOPROGRESSBAR | PROGDLG_MARQUEEPROGRESS),
        0,
        "a bar that moves"
    );
}

/// Shown, then following its commands with Cancel pressed at once.
fn pressing(
    _title: &str,
    started: &mpsc::Sender<io::Result<()>>,
    heard: &mpsc::Receiver<Command>,
    pressed: &AtomicBool,
) {
    started.send(Ok(())).expect("heard");
    follow(heard, pressed, &mut |_| {}, &|| true);
}

#[test]
fn unit_a_dialog_shown_hears_cancel_and_closes_when_dropped() {
    let window = ProgressWindow::show_with("Bounty Board", pressing).expect("shown");
    window.set("Downloading 1.2.0… 40%", 400, 1000);
    let started = std::time::Instant::now();
    while !window.cancelled() {
        assert!(started.elapsed() < Duration::from_secs(10), "Cancel heard");
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(window);
}

#[test]
fn unit_a_dialog_that_cannot_be_shown_says_why() {
    fn refusing(
        _: &str,
        started: &mpsc::Sender<io::Result<()>>,
        _: &mpsc::Receiver<Command>,
        _: &AtomicBool,
    ) {
        started
            .send(Err(io::Error::other("no shell")))
            .expect("heard");
    }
    fn ending(
        _: &str,
        _: &mpsc::Sender<io::Result<()>>,
        _: &mpsc::Receiver<Command>,
        _: &AtomicBool,
    ) {
    }
    let refused = ProgressWindow::show_with("Bounty Board", refusing).err();
    assert_eq!(
        refused.map(|error| error.to_string()),
        Some("no shell".to_owned())
    );
    let ended = ProgressWindow::show_with("Bounty Board", ending).err();
    assert_eq!(
        ended.map(|error| error.to_string()),
        Some("the progress dialog's thread ended".to_owned())
    );
}

#[test]
fn unit_a_line_for_a_dialog_whose_thread_ended_is_dropped_quietly() {
    fn closing(
        _: &str,
        started: &mpsc::Sender<io::Result<()>>,
        _: &mpsc::Receiver<Command>,
        _: &AtomicBool,
    ) {
        started.send(Ok(())).expect("heard");
    }
    let window = ProgressWindow::show_with("Bounty Board", closing).expect("shown");
    std::thread::sleep(Duration::from_millis(50));
    window.set("never shown", 1, 2);
    assert!(!window.cancelled());
}

/// Windows' own dialog, made and never started: it takes every call, and no window comes up.
#[cfg(windows)]
#[test]
fn test_windows_dialog_takes_the_lines_and_the_bar_and_closes() {
    use crate::progress::shown::{drive_opened, made};
    fn unseen(
        title: &str,
        started: &mpsc::Sender<io::Result<()>>,
        heard: &mpsc::Receiver<Command>,
        pressed: &AtomicBool,
    ) {
        drive_opened(|| made(title), started, heard, pressed);
    }
    let (cancelled, logs) = bounty_board_core::log_capture::logs_at(tracing::Level::WARN, || {
        let window = ProgressWindow::show_with("Bounty Board", unseen).expect("made");
        window.set("Preparing 1.2.0…", 0, 0);
        window.set("Downloading 1.2.0… 40%", 400, 1000);
        let cancelled = window.cancelled();
        drop(window);
        cancelled
    });
    assert!(!cancelled, "nobody pressed Cancel");
    assert_eq!(logs, "", "Windows took every call");
}

#[cfg(windows)]
#[test]
fn test_a_dialog_windows_cannot_make_is_told() {
    use crate::progress::shown::drive_opened;
    use windows::{Win32::Foundation::E_ACCESSDENIED, core::Error};
    fn refused(
        _: &str,
        started: &mpsc::Sender<io::Result<()>>,
        heard: &mpsc::Receiver<Command>,
        pressed: &AtomicBool,
    ) {
        drive_opened(|| Err(Error::from(E_ACCESSDENIED)), started, heard, pressed);
    }
    let error = ProgressWindow::show_with("Bounty Board", refused).err();
    assert!(error.is_some_and(|error| error.to_string().contains("0x80070005")));
}

/// Windows' own dialog, in sight: Cancel can be pressed on it by hand (desktop_real: shows a window on the desktop).
#[cfg(windows)]
#[test]
#[ignore = "desktop_real: shows Windows' progress dialog"]
fn desktop_real_windows_progress_dialog_shows_and_closes() {
    let window = ProgressWindow::show("Bounty Board").expect("shown");
    for done in (0..=1000).step_by(100) {
        window.set(&format!("Downloading 1.2.0… {}%", done / 10), done, 1000);
        std::thread::sleep(Duration::from_millis(300));
    }
    assert!(!window.cancelled(), "nobody pressed Cancel");
    drop(window);
}
