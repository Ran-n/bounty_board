/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:10.245111
+ Revised: 	2026/12/23 15:00:21.672366
*/

//! What the window says of updates: the result line, the main button, the line under it and the header's notice.

use crate::{
    FailedUpdate, InstallPhase, InstallState, UpdateProblem, UpdateStatus,
    install::MB,
    notice::{Action, HeaderNotice, Installing, Primary, Tone, UpdateWords, words},
    testing::release,
    wording::problem_text_in,
};
use bounty_board_core::{SourceError, testing::start};
use bounty_board_i18n::{LANGUAGES, Translator};
use jiff::ToSpan;
use std::path::PathBuf;

const NEW: &str = "99.0.0";

/// The result line of `status`, in English, two hours after the app's start.
fn result(status: &UpdateStatus) -> (String, Tone) {
    let translator = Translator::bundled();
    UpdateWords::new(&translator).result(status, "0.16.1", start() + 2.hours())
}

fn out() -> UpdateStatus {
    UpdateStatus {
        offered: Some(release(NEW)),
        latest: Some(release(NEW)),
        checked_at: Some(start()),
        newer: true,
        ..UpdateStatus::default()
    }
}

#[test]
fn unit_the_result_says_what_the_last_check_found() {
    let says = |status: &UpdateStatus, words: &str, tone| {
        assert_eq!(result(status), (words.to_owned(), tone));
    };
    says(&UpdateStatus::default(), "Not checked yet", Tone::Quiet);
    says(&out(), "Version 99.0.0 is out", Tone::News);
    let checking = UpdateStatus {
        checking: true,
        ..out()
    };
    says(&checking, "Checking for a new version…", Tone::Quiet);
    let skipped = UpdateStatus {
        offered: None,
        ..out()
    };
    says(&skipped, "Version 99.0.0 is out (skipped)", Tone::Quiet);
    let no_build = UpdateStatus {
        no_build: Some(release(NEW)),
        ..skipped
    };
    let words = "Version 99.0.0 is out, but has no build for this system yet";
    says(&no_build, words, Tone::Quiet);
    let same = UpdateStatus {
        latest: Some(release("0.16.1")),
        checked_at: Some(start()),
        ..UpdateStatus::default()
    };
    let words = "Bounty Board 0.16.1 is up to date (checked 2 h ago)";
    says(&same, words, Tone::Quiet);
}

#[test]
fn unit_a_failed_check_says_why_without_the_errors_own_words() {
    let errors = [
        (
            SourceError::Unreachable("x: ConnectError".to_owned()),
            "Couldn't check for updates: Couldn't reach GitHub / GitLab. Check the internet connection",
        ),
        (
            SourceError::Layout("x: unexpected answer".to_owned()),
            "Couldn't check for updates: GitHub / GitLab sent an answer the app doesn't understand",
        ),
    ];
    for (error, words) in errors {
        let status = UpdateStatus {
            error: Some(error),
            ..out()
        };
        let (text, tone) = result(&status);
        assert!(text.starts_with(words), "{text}");
        assert!(!text.contains("x:") && tone == Tone::Wrong);
    }
}

/// An install in `phase`, of which 400 of 1000 bytes came.
fn state(phase: InstallPhase) -> InstallState {
    InstallState {
        done: 400,
        total: Some(1000),
        ..InstallState::new(phase, NEW)
    }
}

/// The main button and the header's notice, as label and action.
type Offered = (Option<(String, Action)>, Option<(String, Option<Action>)>);

fn offered(state: &InstallState, installing: Installing) -> Offered {
    let translator = Translator::bundled();
    let (words, new) = (UpdateWords::new(&translator), release(NEW));
    let primary = words.primary(state, Some(&new), installing);
    let header = words.header(state, Some(&new), installing);
    (
        primary.map(|Primary { label, action }| (label, action)),
        header.map(|HeaderNotice { label, action }| (label, action)),
    )
}

#[test]
fn unit_the_button_and_the_header_follow_the_install() {
    let both = |phase, primary: (&str, Action), header: (&str, Option<Action>)| {
        let found = offered(&state(phase), Installing::Possible);
        let primary = (primary.0.to_owned(), primary.1);
        let header = (header.0.to_owned(), header.1);
        assert_eq!(found, (Some(primary), Some(header)), "{phase:?}");
    };
    let install = ("Install 99.0.0", Action::Install);
    both(InstallPhase::Idle, install, (install.0, Some(install.1)));
    both(
        InstallPhase::Failed,
        install,
        ("Version 99.0.0 is out", None),
    );
    let restart = ("Restart to update", Action::Restart);
    both(InstallPhase::Ready, restart, (restart.0, Some(restart.1)));
    let wait = Action::Wait;
    both(
        InstallPhase::CheckingFolder,
        ("Preparing 99.0.0…", wait),
        ("Downloading… 40%", Some(wait)),
    );
    both(
        InstallPhase::Downloading,
        ("Downloading 99.0.0… 40%", wait),
        ("Downloading… 40%", Some(wait)),
    );
}

#[test]
fn unit_without_a_size_the_download_counts_megabytes() {
    let state = InstallState {
        done: 12 * MB,
        ..InstallState::new(InstallPhase::Downloading, NEW)
    };
    let (primary, header) = offered(&state, Installing::Possible);
    assert_eq!(primary.expect("a button").0, "Downloading 99.0.0… 12 MB");
    assert_eq!(header.expect("a notice").0, "Downloading… 12 MB");
}

#[test]
fn unit_what_cannot_be_installed_is_only_told_and_nothing_new_says_nothing() {
    let impossible = Installing::from(false);
    let (primary, header) = offered(&InstallState::default(), impossible);
    assert_eq!(primary, None);
    assert_eq!(header, Some(("Version 99.0.0 is out".to_owned(), None)));
    let words = words();
    let idle = InstallState::default();
    for installing in [Installing::from(true), impossible] {
        assert_eq!(words.primary(&idle, None, installing), None);
        assert_eq!(words.header(&idle, None, installing), None);
    }
}

#[test]
fn unit_the_line_under_the_button_says_it_is_ready_or_why_it_failed() {
    let translator = Translator::bundled();
    let words = UpdateWords::new(&translator);
    assert_eq!(words.install_line(&InstallState::default()), None);
    let (ready, tone) = words
        .install_line(&state(InstallPhase::Ready))
        .expect("a line");
    assert!(ready.starts_with("Version 99.0.0 is downloaded and checked"));
    assert_eq!(tone, Tone::Quiet);
    let failed = |problem: Option<UpdateProblem>, path: Option<&str>| InstallState {
        problem,
        path: path.map(PathBuf::from),
        ..state(InstallPhase::Failed)
    };
    assert_eq!(
        words.install_line(&failed(Some(UpdateProblem::Cancelled), None)),
        None,
        "the user's own quitting"
    );
    for (state, why) in [
        (failed(None, None), "the new files couldn't be copied"),
        (
            failed(Some(UpdateProblem::NotWritable), None),
            "can't update the app folder ?",
        ),
        (
            failed(
                Some(UpdateProblem::NotWritable),
                Some("C:/Program Files/BB"),
            ),
            "can't update the app folder C:/Program Files/BB",
        ),
    ] {
        let (text, tone) = words.install_line(&state).expect("a line");
        let start = format!("Couldn't install version 99.0.0: {why}");
        assert!(text.starts_with(&start), "{text}");
        assert_eq!(tone, Tone::Wrong);
    }
}

#[test]
fn unit_the_first_start_after_an_update_says_how_it_went() {
    let translator = Translator::bundled();
    let words = UpdateWords::new(&translator);
    assert_eq!(words.updated("0.16.1"), "Updated to 0.16.1");
    let failed = FailedUpdate {
        version: "0.17.0".to_owned(),
        problem: UpdateProblem::Busy,
        detail: "in use".to_owned(),
    };
    let text = words.failed_update(&failed);
    let start = "The update to 0.17.0 failed: the app folder was in use";
    assert!(text.starts_with(start), "{text}");
}

#[test]
fn test_every_problem_has_words_in_every_language() {
    let translator = Translator::bundled();
    for (code, _) in LANGUAGES {
        translator.choose(code);
        for problem in UpdateProblem::ALL {
            let said = problem_text_in(&translator, problem, None);
            assert!(!said.is_empty(), "{problem:?} in {code}");
            assert_ne!(said, problem.key(), "{code}");
        }
    }
}

#[test]
fn test_an_unsigned_update_is_refused_in_words_the_user_reads() {
    let translator = Translator::bundled();
    let german =
        "dieses Update ist nicht von Bounty Board signiert, deshalb wurde es nicht installiert.";
    for (code, words) in [
        (
            "en",
            "this update isn't signed by Bounty Board, so it wasn't installed.",
        ),
        ("de", german),
    ] {
        translator.choose(code);
        let said = problem_text_in(&translator, UpdateProblem::Unsigned, None);
        assert_eq!(said, words);
    }
}

#[test]
fn test_while_preparing_the_button_is_dimmed_and_says_how_far() {
    for (phase, label) in [
        (InstallPhase::CheckingFolder, "Preparing 99.0.0…"),
        (InstallPhase::Downloading, "Downloading 99.0.0… 40%"),
    ] {
        let (button, _) = offered(&state(phase), Installing::Possible);
        assert_eq!(button, Some((label.to_owned(), Action::Wait)));
    }
}

#[test]
fn test_the_header_counts_megabytes_when_the_size_is_unknown() {
    let state = InstallState {
        done: 7 * MB,
        ..InstallState::new(InstallPhase::Downloading, NEW)
    };
    let (_, header) = offered(&state, Installing::Possible);
    assert_eq!(header.expect("a notice").0, "Downloading… 7 MB");
}
