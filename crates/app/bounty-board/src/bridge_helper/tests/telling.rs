/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 19:20:29.895874
+ Revised: 	2026/12/21 20:11:39.453802
*/

//! What the bridge's `pythonw.exe` can't log, told where the person sees it: a 0.x copy starts it with no console and
//! no standard streams, so an error output alone would say it to nobody.

use super::{Captured, Recorder, assert_swapped, data, finish_args, setup_steps};
use crate::{
    bridge_helper::{Helper, Process, RealProcess, data_unusable},
    failure::{ErrorBox, Failure, Reading, tests::Recorded},
    paths::DataFolder,
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

/// A process whose log can't be opened (`unlogged`), writing its steps among the world's and keeping what it told.
struct Telling<'a> {
    world: &'a Recorder,
    unlogged: Option<&'static str>,
    told: Vec<Failure>,
}

impl<'a> Telling<'a> {
    fn on(world: &'a Recorder) -> Self {
        Self {
            world,
            unlogged: None,
            told: Vec::new(),
        }
    }
}

impl Process for Telling<'_> {
    fn open_log(&mut self, logs: &Path) -> Result<(), String> {
        self.world.note(format!("logging {}", logs.display()));
        self.unlogged.map_or(Ok(()), |error| Err(error.to_owned()))
    }

    fn install_crash_hooks(&mut self) {
        self.world.note("crash hooks".to_owned());
    }

    fn tell(&mut self, failure: &Failure) {
        self.world.note(format!("told {}", failure.reason));
        self.told.push(failure.clone());
    }
}

/// A box the test still reads once the process owns it.
struct Shared(Arc<Recorded>);

impl ErrorBox for Shared {
    fn show(&self, text: &str) -> Result<(), String> {
        self.0.show(text)
    }
}

fn real_process(reading: Reading, error_box: &Arc<Recorded>) -> RealProcess {
    RealProcess {
        reading,
        error_box: Box::new(Shared(Arc::clone(error_box))),
    }
}

fn a_failure() -> Failure {
    Failure {
        reason: "the reason, for the log".to_owned(),
        told: Some("what the person reads".to_owned()),
    }
}

#[test]
fn regression_a_data_folder_the_helper_cant_use_is_told_and_nothing_moves() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let file = scratch.path().join("data");
    std::fs::write(&file, "not a folder").expect("a file where the data folder goes");
    let error = DataFolder::at(file).expect_err("a file is no data folder");
    let world = Recorder::default();
    let mut process = Telling::on(&world);
    assert_eq!(data_unusable(&error, &mut process), 1);
    assert_eq!(
        world.steps(),
        [format!(
            "told Bounty Board's update helper can't use its data folder: {error}"
        )],
        "nothing is waited for, moved or started"
    );
    let told = process.told[0].told.clone().expect("the person is told");
    assert!(told.contains(&error.to_string()), "{told}");
}

#[test]
fn regression_a_log_the_helper_cant_open_is_told_once_the_swap_is_done() {
    let (_folder, data) = data();
    let world = Recorder::default();
    let source = "C:/data/updates/0.17.0/app";
    let mut args = finish_args(&[
        "--source",
        source,
        "--target",
        "C:/apps/bb",
        "--wait-pid",
        "4242",
    ]);
    args.extend(["--from-version", "0.17.0"]);
    let mut process = Telling {
        unlogged: Some("access is denied"),
        ..Telling::on(&world)
    };
    let helper = Helper {
        data: &data,
        world: &world,
        program: &Ok(PathBuf::from("C:/apps/bb/app/pythonw.exe")),
    };
    assert_eq!(helper.run(&args, &mut process), 0);
    let steps = world.steps();
    assert_eq!(steps[..2], setup_steps(&data), "{steps:?}");
    assert_swapped(&steps[2..], source, Path::new("C:/apps/bb"));
    assert_eq!(
        steps.last().map(String::as_str),
        Some("told Bounty Board's update helper couldn't open its log: access is denied"),
        "the box comes last, so the update never waits for a click: {steps:?}"
    );
    let told = process.told[0].told.clone().expect("the person is told");
    assert!(told.contains("access is denied"), "{told}");
}

#[test]
fn regression_an_unlogged_update_is_not_said_to_leave_no_record() {
    // Only the log is missing: finish() still writes updates/result.json and the next start reports it, so the box
    // must not say the update left no record.
    let translator = bounty_board_i18n::Translator::bundled();
    translator.choose("en");
    assert_eq!(
        translator.t(
            "startup.update_unlogged",
            &[("reason", &"access is denied")]
        ),
        "Bounty Board's update helper couldn't open its log, so this update's details weren't logged \
         (access is denied)."
    );
    for (code, _) in bounty_board_i18n::LANGUAGES {
        translator.choose(code);
        let told = translator.t(
            "startup.update_unlogged",
            &[("reason", &"access is denied")],
        );
        assert!(told.contains("access is denied"), "{code}: {told}");
    }
}

#[test]
fn unit_a_log_that_opens_tells_nothing() {
    let (_folder, data) = data();
    let world = Recorder::default();
    let mut process = Telling::on(&world);
    let helper = Helper {
        data: &data,
        world: &world,
        program: &Ok(PathBuf::from("C:/apps/bb/app/pythonw.exe")),
    };
    helper.run(&["-c", "BOUNTY_BOARD_MINIMIZED"], &mut process);
    assert!(process.told.is_empty(), "{:?}", world.steps());
}

#[test]
fn unit_the_real_process_shows_the_box_when_nothing_reads_its_error_output() {
    let shown = Arc::new(Recorded::default());
    real_process(Reading::Unread, &shown).tell(&a_failure());
    assert_eq!(shown.shown(), ["what the person reads"]);
}

#[test]
fn unit_the_real_process_shows_no_box_when_its_error_output_is_read() {
    let shown = Arc::new(Recorded::default());
    real_process(Reading::Read, &shown).tell(&a_failure());
    assert!(shown.shown().is_empty());
}

#[test]
fn unit_a_box_the_real_process_cant_show_is_logged_with_its_text() {
    let broken = Arc::new(Recorded {
        shown: Mutex::default(),
        broken: true,
    });
    let log = Captured::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    tracing::subscriber::with_default(subscriber, || {
        real_process(Reading::Unread, &broken).tell(&a_failure());
    });
    let log = log.text();
    assert!(
        log.contains("could not be shown (no user32 here): what the person reads"),
        "{log}"
    );
}

#[test]
fn regression_a_logon_or_a_start_with_nothing_asked_never_speaks_of_an_update() {
    // The 0.x start-at-logon entry runs this program too: a log it can't open there is the app's own to tell (it opens
    // the same folder), and a box about "this update's details" would be false.
    for args in [
        &["-c", "BOUNTY_BOARD_MINIMIZED"][..],
        &["--something-else"][..],
    ] {
        let (_folder, data) = data();
        let world = Recorder::default();
        let mut process = Telling {
            unlogged: Some("access is denied"),
            ..Telling::on(&world)
        };
        let helper = Helper {
            data: &data,
            world: &world,
            program: &Ok(PathBuf::from("C:/apps/bb/app/pythonw.exe")),
        };
        helper.run(args, &mut process);
        assert!(process.told.is_empty(), "{args:?}: {:?}", world.steps());
    }
}
