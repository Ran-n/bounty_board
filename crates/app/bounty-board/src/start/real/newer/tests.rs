/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:53:29.011174
+ Revised: 	2026/12/23 17:22:57.749605
*/

//! The newer-data offer: the Yes/No box it asks Windows for, and what it does with each answer, each release the feeds
//! name and each install that fails, on fake feeds, downloads and installers only.

mod download;
mod fakes;

pub use fakes::{Answering, Fakes, OUT, RUNNING, Watching};

use super::{
    Offer, Offering,
    question::{QUESTION_FLAGS, YES, ask_with},
};
use crate::failure::tests::read_wide;
use bounty_board_core::SourceError;
use bounty_board_settings::{SettingsRepository, testing::FakeSettings};
use bounty_board_update::{
    UpdateError, UpdateProblem,
    install::{SETUP_LOG, SETUP_NOTE},
    testing::{Files, Outcome, release, release_with},
};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

/// Settings that skip `OUT` and never check by themselves.
fn skipping_and_not_checking() -> Arc<FakeSettings> {
    let settings = Arc::new(FakeSettings::default());
    settings
        .update(&mut |s| {
            s.updates.skipped = OUT.to_owned();
            s.updates.check = false;
        })
        .expect("not locked");
    settings
}

/// What the offer did, and how often it asked to quit.
fn offer(fakes: &Fakes, question: &Answering) -> (Offer, usize) {
    offer_watched(fakes, question, &Watching::default(), &|| false)
}

/// The same, its download shown in `progress`, `quitting` saying whether a quit was asked meanwhile.
fn offer_watched(
    fakes: &Fakes,
    question: &Answering,
    progress: &Watching,
    quitting: &dyn Fn() -> bool,
) -> (Offer, usize) {
    let mut quits = 0;
    let offering = Offering {
        updater: &fakes.updater,
        question,
        newer: "NEWER",
        progress,
        quitting,
    };
    let offer = offering.run(&mut || {
        quits += 1;
        true
    });
    (offer, quits)
}

fn scratch() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let (app, updates) = (scratch.path().join("app"), scratch.path().join("updates"));
    (scratch, app, updates)
}

#[test]
fn regression_a_skipped_version_is_offered_for_newer_data_with_the_automatic_check_off() {
    // A database a newer version wrote ended the start with a box: the updater was never asked.
    let (_scratch, app, updates) = scratch();
    let fakes = Fakes::new(
        Ok(release(OUT)),
        skipping_and_not_checking(),
        Some(app.clone()),
        &updates,
    );
    let question = Answering::with(Ok(true));
    assert_eq!(offer(&fakes, &question), (Offer::Restarting, 1));
    assert_eq!(fakes.feed.calls(), 1, "asked at once");
    let asked = question.asked();
    let words = bounty_board_i18n::t_with("startup.database_newer_update", &[("version", &OUT)]);
    assert_eq!(
        asked,
        [format!("NEWER\n\n{words}")],
        "the newer-data message stays in view"
    );
    assert_eq!(fakes.downloader.calls().len(), 1);
    let started = fakes.installer.started();
    assert_eq!(started.len(), 1, "{started:?}");
    assert_eq!(
        (started[0].1.clone(), started[0].2.as_str()),
        (app, RUNNING)
    );
}

#[test]
fn regression_a_setup_that_stopped_is_told_in_the_next_question() {
    // No window opens on newer data, so the question came back without a word on why the last Yes changed nothing.
    let (_scratch, app, updates) = scratch();
    let fakes = Fakes::new(
        Ok(release(OUT)),
        skipping_and_not_checking(),
        Some(app),
        &updates,
    );
    std::fs::create_dir_all(&updates).expect("the updates folder");
    std::fs::write(
        updates.join(SETUP_NOTE),
        format!(r#"{{"version":"{OUT}"}}"#),
    )
    .expect("a note");
    let question = Answering::with(Ok(false));
    offer(&fakes, &question);
    offer(&fakes, &question);
    let [first, second] = question.asked().try_into().expect("asked at each start");
    let log = updates.join(SETUP_LOG).display().to_string();
    let (why, rest) = first.split_once("\n\n").expect("the failure first");
    assert!(why.contains(OUT) && why.contains(&log), "{why}");
    assert_eq!(rest, second, "told once");
}

#[test]
fn test_no_is_respected_and_nothing_is_downloaded() {
    let (_scratch, app, updates) = scratch();
    let fakes = Fakes::new(
        Ok(release(OUT)),
        skipping_and_not_checking(),
        Some(app),
        &updates,
    );
    assert_eq!(
        offer(&fakes, &Answering::with(Ok(false))),
        (Offer::Declined, 0)
    );
    assert!(fakes.downloader.calls().is_empty() && fakes.installer.started().is_empty());
}

#[test]
fn test_nothing_is_offered_when_there_is_nothing_to_install() {
    let unreachable = SourceError::Unreachable("GitHub: Io: connection refused".to_owned());
    let cases = [
        ("feeds down", Err(unreachable), true),
        ("same version", Ok(release(RUNNING)), true),
        ("older version", Ok(release("0.19.0")), true),
        (
            "no signed build",
            Ok(release_with(OUT, Files::Unsigned)),
            true,
        ),
        ("a build from source", Ok(release(OUT)), false),
    ];
    for (case, answer, release_build) in cases {
        let (_scratch, app, updates) = scratch();
        let app = release_build.then_some(app);
        let fakes = Fakes::new(answer, skipping_and_not_checking(), app, &updates);
        let question = Answering::with(Ok(true));
        assert_eq!(offer(&fakes, &question), (Offer::None, 0), "{case}");
        assert!(question.asked().is_empty(), "{case}: never asked");
        assert!(fakes.downloader.calls().is_empty(), "{case}");
    }
}

#[test]
fn regression_a_build_from_source_never_asks_the_feeds_at_start() {
    // The feeds were asked first and the build's kind only after: a build from source reached GitHub and GitLab on
    // every start with newer data, for an update it could never install.
    let (_scratch, _app, updates) = scratch();
    let fakes = Fakes::new(
        Ok(release(OUT)),
        skipping_and_not_checking(),
        None,
        &updates,
    );
    let question = Answering::with(Ok(true));
    assert_eq!(offer(&fakes, &question), (Offer::None, 0));
    assert_eq!(fakes.feed.calls(), 0, "the feeds were never asked");
    assert!(question.asked().is_empty());
}

#[test]
fn test_a_question_that_cannot_be_asked_leaves_the_newer_data_box() {
    let (_scratch, app, updates) = scratch();
    let fakes = Fakes::new(
        Ok(release(OUT)),
        skipping_and_not_checking(),
        Some(app),
        &updates,
    );
    let question = Answering::with(Err("no user32 here".to_owned()));
    assert_eq!(offer(&fakes, &question), (Offer::None, 0));
    assert!(fakes.downloader.calls().is_empty());
}

#[test]
fn test_a_download_that_fails_says_why_in_the_updaters_words() {
    let (_scratch, app, updates) = scratch();
    let fakes = Fakes::new(
        Ok(release(OUT)),
        skipping_and_not_checking(),
        Some(app),
        &updates,
    );
    let damaged = UpdateError::new(UpdateProblem::Damaged, "checksum mismatch");
    fakes.downloader.set_outcome(Outcome::Fail(damaged));
    let (offer, quits) = offer(&fakes, &Answering::with(Ok(true)));
    let why = bounty_board_update::problem_text(UpdateProblem::Damaged, None);
    let told = bounty_board_i18n::t_with(
        "settings.updates.install_failed",
        &[("version", &OUT), ("error", &why)],
    );
    assert_eq!((offer, quits), (Offer::Failed(told), 0));
    assert!(fakes.installer.started().is_empty());
}

#[test]
fn test_a_folder_that_cannot_be_written_says_so() {
    let (_scratch, app, updates) = scratch();
    let fakes = Fakes::new(
        Ok(release(OUT)),
        skipping_and_not_checking(),
        Some(app),
        &updates,
    );
    *fakes.installer.access.lock().expect("not poisoned") =
        bounty_board_update::FolderAccess::Refused;
    let (Offer::Failed(told), 0) = offer(&fakes, &Answering::with(Ok(true))) else {
        panic!("not failed");
    };
    assert!(told.contains(OUT), "{told}");
    assert!(fakes.downloader.calls().is_empty());
}

#[test]
fn test_the_question_is_a_yes_no_box_titled_with_the_app() {
    let calls = Mutex::new(Vec::new());
    let answer = ask_with("install?", |text, title, flags| {
        calls
            .lock()
            .expect("not poisoned")
            .push((read_wide(text), read_wide(title), flags));
        YES
    });
    assert_eq!(answer, Ok(true));
    let calls = calls.into_inner().expect("not poisoned");
    assert_eq!(
        calls,
        [(
            "install?".to_owned(),
            "Bounty Board".to_owned(),
            QUESTION_FLAGS
        )]
    );
    assert_eq!(QUESTION_FLAGS & 0xF, 0x4, "Yes and No");
    assert_eq!(ask_with("install?", |_, _, _| 7), Ok(false), "No");
    assert!(ask_with("install?", |_, _, _| 0).is_err(), "no box");
}
