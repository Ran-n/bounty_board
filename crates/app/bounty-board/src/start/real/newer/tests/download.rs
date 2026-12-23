/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 20:18:13.184692
+ Revised: 	2026/12/23 17:35:08.842396
*/

//! The newer-data update's download: its progress shown while it runs, Cancel on it, a quit asked meanwhile, and a
//! progress that can't be shown, on the fake updater and a fake progress (Windows' dialog is never shown here).

use super::{Answering, Fakes, OUT, Watching, offer_watched, scratch, skipping_and_not_checking};
use crate::start::real::newer::Offer;
use bounty_board_update::{
    InstallPhase,
    testing::{Gate, release},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// Fakes whose download stops at 400 of 1000 bytes until the gate opens.
fn held_at_40(app: std::path::PathBuf, updates: &std::path::Path) -> (Fakes, Gate) {
    let fakes = Fakes::new(
        Ok(release(OUT)),
        skipping_and_not_checking(),
        Some(app),
        updates,
    );
    let gate = Gate::default();
    *fakes.downloader.total.lock().expect("not poisoned") = Some(1000);
    *fakes.downloader.steps.lock().expect("not poisoned") = vec![400, 1000];
    *fakes.downloader.hold.lock().expect("not poisoned") = Some(gate.clone());
    (fakes, gate)
}

/// A line of the download under way, past "Preparing…".
fn downloading(line: &(String, u64, u64)) -> bool {
    line.1 > 0
}

/// Any line.
fn any(_: &(String, u64, u64)) -> bool {
    true
}

/// Once `progress` showed a line `shown` takes, waits `then` and runs `and`, on a thread of its own.
fn once_shown(
    progress: &Watching,
    shown: fn(&(String, u64, u64)) -> bool,
    then: Duration,
    and: impl FnOnce() + Send + 'static,
) -> std::thread::JoinHandle<()> {
    let progress = progress.clone();
    std::thread::spawn(move || {
        let started = Instant::now();
        while !progress.lines().iter().any(shown) {
            assert!(started.elapsed() < Duration::from_secs(10), "a line shown");
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(then);
        and();
    })
}

#[test]
fn regression_the_download_shows_how_far_it_is_then_the_new_version_starts() {
    // Yes started a download on the start's thread with nothing on screen until the new version opened.
    let _alone = crate::one_language::language_alone();
    let (_scratch, app, updates) = scratch();
    let (fakes, gate) = held_at_40(app, &updates);
    let progress = Watching::default();
    let opener = once_shown(&progress, downloading, Duration::ZERO, move || gate.open());
    let answer = Answering::with(Ok(true));
    let (offer, quits) = offer_watched(&fakes, &answer, &progress, &|| false);
    opener.join().expect("opened");
    assert_eq!((offer, quits), (Offer::Restarting, 1));
    assert_eq!(progress.shown(), 1);
    let lines = progress.lines();
    let (text, done, total) = lines
        .iter()
        .find(|line| downloading(line))
        .cloned()
        .expect("a line of the download");
    let expected = bounty_board_i18n::t_with(
        "settings.updates.downloading",
        &[("version", &OUT), ("percent", &40)],
    );
    assert_eq!((text, done, total), (expected, 400, 1000));
    assert_eq!(fakes.installer.started().len(), 1);
}

#[test]
fn regression_cancel_on_the_progress_stops_the_download_and_starts_nothing() {
    let (_scratch, app, updates) = scratch();
    let (fakes, gate) = held_at_40(app, &updates);
    let progress = Watching {
        cancel_after: Some(1),
        ..Watching::default()
    };
    let opener = once_shown(&progress, any, Duration::from_millis(500), move || {
        gate.open();
    });
    let answer = Answering::with(Ok(true));
    let (offer, quits) = offer_watched(&fakes, &answer, &progress, &|| false);
    opener.join().expect("opened");
    assert_eq!((offer, quits), (Offer::Cancelled, 0));
    assert!(fakes.installer.started().is_empty(), "nothing started");
    assert_eq!(
        fakes.updater.installs.state().phase,
        InstallPhase::Idle,
        "back to nothing prepared"
    );
    assert!(!updates.join(OUT).join("bounty-board.exe").exists());
}

#[test]
fn regression_a_quit_asked_during_the_download_stops_it_and_starts_nothing() {
    // Ctrl+C in a console only put a quit on the quit path, which nobody read while the start downloaded.
    let (_scratch, app, updates) = scratch();
    let (fakes, gate) = held_at_40(app, &updates);
    let progress = Watching::default();
    let asked = Arc::new(AtomicBool::new(false));
    let opener = {
        let asked = Arc::clone(&asked);
        once_shown(&progress, any, Duration::ZERO, move || {
            asked.store(true, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(300));
            gate.open();
        })
    };
    let answer = Answering::with(Ok(true));
    let quitting = || asked.load(Ordering::SeqCst);
    let (offer, quits) = offer_watched(&fakes, &answer, &progress, &quitting);
    opener.join().expect("opened");
    assert_eq!((offer, quits), (Offer::Stopped, 0));
    assert!(fakes.installer.started().is_empty(), "nothing started");
    assert!(
        fakes.updater.installs.download_thread().is_none(),
        "the download thread ended"
    );
}

#[test]
fn test_a_quit_asked_once_the_download_is_ready_starts_nothing_and_keeps_it() {
    let (_scratch, app, updates) = scratch();
    let fakes = Fakes::new(
        Ok(release(OUT)),
        skipping_and_not_checking(),
        Some(app),
        &updates,
    );
    fakes.updater.installs.prepare(&release(OUT));
    let answer = Answering::with(Ok(true));
    let (offer, quits) = offer_watched(&fakes, &answer, &Watching::default(), &|| true);
    assert_eq!((offer, quits), (Offer::Stopped, 0));
    assert!(fakes.installer.started().is_empty());
    assert_eq!(
        fakes.updater.installs.state().phase,
        InstallPhase::Ready,
        "offered as Restart to update at the next start"
    );
}

#[test]
fn test_a_progress_that_cannot_be_shown_leaves_the_download_running() {
    let (_scratch, app, updates) = scratch();
    let fakes = Fakes::new(
        Ok(release(OUT)),
        skipping_and_not_checking(),
        Some(app),
        &updates,
    );
    let progress = Watching {
        refuse: true,
        ..Watching::default()
    };
    let answer = Answering::with(Ok(true));
    let (offer, quits) = offer_watched(&fakes, &answer, &progress, &|| false);
    assert_eq!((offer, quits), (Offer::Restarting, 1));
    assert!(progress.lines().is_empty());
}
