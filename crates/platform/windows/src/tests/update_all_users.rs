/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 18:36:30.161978
+ Revised: 	2026/12/24 19:21:26.975017
*/

//! A copy installed for all users: its setup run through the administrator helper (`update/all_users.rs`), here without
//! those rights on scratch files. The app asks before it closes, and the helper starts only a signed newer setup, from
//! a copy beside the uninstaller.

use super::{
    fakes::{RecordingSpawner, locked},
    update_elevated::{NEW, RUNNING, Scratch, elevating},
    update_world::TestWorld,
};
use crate::{
    installed::Install,
    packaged::{EXECUTABLE, Packaged},
    update::{
        UpdateWorld, WindowsUpdateInstaller,
        all_users::{REOPEN_FLAG, REOPENER, reopen, setup_arguments},
        elevated::{DONE, FAILED, REASON, REPLACE_FLAG, Replace, run},
        setup::SETUP_WAIT,
    },
};
use bounty_board_core::log_capture::logs_at;
use bounty_board_update::{
    Reopen, UpdateError, UpdateInstaller, UpdateProblem,
    install::{SETUP_LOG, SETUP_NOTE},
    names::{Build, SETUP_KEPT, TARGET},
};
use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tracing::Level;

const CLOSING: &str = "4242";

/// A world whose installer put the app there for all users.
fn shared() -> TestWorld {
    on(RecordingSpawner::new())
}

fn on(spawner: Arc<RecordingSpawner>) -> TestWorld {
    let mut world = TestWorld::new(spawner);
    world.all_users = true;
    world
}

fn setup_of(version: &str) -> Scratch {
    Scratch::kept_as(SETUP_KEPT, version, version, Build::Setup)
}

fn helper(scratch: &Scratch, closing: &str, world: &dyn UpdateWorld) -> u8 {
    let job = Replace {
        program: &scratch.program(),
        running: RUNNING,
        keys: &scratch.keys,
    };
    run(
        &job,
        &[scratch.download.clone().into(), closing.into()],
        world,
    )
}

fn staged(scratch: &Scratch) -> PathBuf {
    scratch.root.path().join(SETUP_KEPT)
}

fn reason(scratch: &Scratch) -> String {
    let note = scratch
        .download
        .with_file_name(format!("{SETUP_KEPT}{REASON}"));
    fs::read_to_string(note).expect("the reason")
}

/// The app's updater of a copy for all users in `scratch`.
fn updater(scratch: &Scratch, world: Arc<TestWorld>) -> WindowsUpdateInstaller {
    let packaged = Packaged::new(Some(TARGET), Some(scratch.program()));
    WindowsUpdateInstaller::new(packaged, world).with_install(Some(Install {
        location: scratch.root.path().to_path_buf(),
        all_users: true,
    }))
}

fn start(scratch: &Scratch, world: Arc<TestWorld>) -> Result<(), UpdateError> {
    let app = scratch.root.path().join("app");
    updater(scratch, world).start(&scratch.download, &app, RUNNING)
}

fn note(scratch: &Scratch) -> PathBuf {
    scratch.root.path().join("updates").join(SETUP_NOTE)
}

#[test]
fn unit_the_setup_is_told_its_mode_and_to_touch_nothing_of_the_users() {
    let arguments = setup_arguments(
        Path::new(r"C:\Program Files\Bounty Board\"),
        (SETUP_WAIT, 7),
    );
    assert_eq!(
        arguments,
        [
            "/VERYSILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            r"/DIR=C:\Program Files\Bounty Board",
            "/WAITFORAPP=120",
            "/WAITPID=7",
            "/ALLUSERS",
            r"/LOG=C:\Program Files\Bounty Board\setup.log",
        ]
    );
}

#[test]
fn test_the_helper_starts_a_proven_copy_of_the_setup_beside_the_uninstaller() {
    let scratch = setup_of("1.2.0");
    let log = scratch.root.path().join(SETUP_LOG);
    fs::write(&log, "an earlier setup's").unwrap();
    let world = shared();
    assert_eq!(helper(&scratch, CLOSING, &world), DONE);
    let [launch] = &world.spawner.starts()[..] else {
        panic!("one start")
    };
    assert_eq!(
        launch.program,
        staged(&scratch),
        "never the user's own file"
    );
    let expected = setup_arguments(scratch.root.path(), (SETUP_WAIT, 4242));
    let expected: Vec<OsString> = expected.into_iter().map(Into::into).collect();
    assert_eq!(launch.args, expected);
    assert_eq!(fs::read(staged(&scratch)).unwrap(), NEW);
    assert_eq!(*locked(&world.at_restart), [staged(&scratch)]);
    assert!(!log.exists());
    assert_eq!(
        fs::read(scratch.program()).unwrap(),
        b"MZ old",
        "the setup replaces it once the app has closed"
    );
}

#[test]
fn test_the_helper_starts_no_unproven_older_or_other_file() {
    let changed = setup_of("1.2.0");
    fs::write(&changed.download, b"MZ someone else's").unwrap();
    let mut untrusted = setup_of("1.2.0");
    untrusted.keys = vec!["00".repeat(32)];
    let portable = Scratch::kept_as(SETUP_KEPT, "1.2.0", "1.2.0", Build::Portable);
    for (scratch, problem) in [
        (changed, UpdateProblem::Damaged),
        (untrusted, UpdateProblem::Unsigned),
        (setup_of(RUNNING), UpdateProblem::Unsigned),
        (portable, UpdateProblem::Unsigned),
    ] {
        let world = shared();
        assert_eq!(helper(&scratch, CLOSING, &world), FAILED);
        assert!(world.spawner.starts().is_empty());
        assert!(!staged(&scratch).exists(), "the copy is gone");
        let said = reason(&scratch);
        assert!(said.starts_with(&format!("{problem} ")), "{said}");
    }
}

#[test]
fn test_the_helper_refuses_a_portable_copy_and_what_is_no_process() {
    let scratch = setup_of("1.2.0");
    let world = shared();
    assert_eq!(helper(&scratch, "the app", &world), FAILED);
    assert!(reason(&scratch).contains("is no process"));
    let loose = scratch.root.path().join(EXECUTABLE);
    let job = Replace {
        program: &loose,
        running: RUNNING,
        keys: &scratch.keys,
    };
    fs::remove_file(
        scratch
            .download
            .with_file_name(format!("{SETUP_KEPT}{REASON}")),
    )
    .unwrap();
    let arguments = [scratch.download.clone().into(), CLOSING.into()];
    assert_eq!(run(&job, &arguments, &world), FAILED);
    assert!(reason(&scratch).contains("isn't installed for all users"));
    // Nor a copy installed for one user, whose folder looks the same.
    fs::remove_file(
        scratch
            .download
            .with_file_name(format!("{SETUP_KEPT}{REASON}")),
    )
    .unwrap();
    let mut own = shared();
    own.all_users = false;
    assert_eq!(helper(&scratch, CLOSING, &own), FAILED);
    assert!(reason(&scratch).contains("isn't installed for all users"));
    assert!(world.spawner.starts().is_empty() && own.spawner.starts().is_empty());
}

#[test]
fn test_a_setup_that_cant_start_is_told_and_its_copy_deleted() {
    let scratch = setup_of("1.2.0");
    let world = on(RecordingSpawner::failing(io::ErrorKind::NotFound));
    assert_eq!(helper(&scratch, CLOSING, &world), FAILED);
    assert!(reason(&scratch).starts_with(&format!("{} ", UpdateProblem::Start)));
    assert!(!staged(&scratch).exists());
}

#[test]
fn test_a_copy_windows_wont_delete_later_doesnt_stop_the_update() {
    let scratch = setup_of("1.2.0");
    let mut world = shared();
    world.keeps_at_restart = true;
    let (code, logs) = logs_at(Level::ERROR, || helper(&scratch, CLOSING, &world));
    assert_eq!(code, DONE);
    assert!(logs.contains("stays until the next update"), "{logs}");
}

#[test]
fn test_the_app_asks_for_the_setup_and_leaves_the_note_for_the_next_start() {
    let scratch = setup_of("1.2.0");
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = asked.clone();
    let world = elevating(RecordingSpawner::new(), move |program, arguments| {
        locked(&seen).push((program.to_path_buf(), arguments.to_vec()));
        Ok(0)
    });
    start(&scratch, world.clone()).unwrap();
    let arguments = vec![
        REPLACE_FLAG.into(),
        scratch.download.clone().into(),
        CLOSING.into(),
    ];
    assert_eq!(*locked(&asked), [(scratch.program(), arguments)]);
    let [waiting] = &world.spawner.starts()[..] else {
        panic!("only what opens the app again: the helper starts the setup")
    };
    let reopener = scratch.download.with_file_name(REOPENER);
    assert_eq!(waiting.program, reopener);
    assert_eq!(
        fs::read(&reopener).unwrap(),
        b"MZ old",
        "a copy: the setup replaces the program"
    );
    let log_file = scratch.root.path().join(SETUP_LOG);
    let expected: [OsString; 4] = [
        REOPEN_FLAG.into(),
        scratch.program().into(),
        log_file.into(),
        CLOSING.into(),
    ];
    assert_eq!(waiting.args, expected);
    let said: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(note(&scratch)).unwrap()).unwrap();
    let log = scratch.root.path().join(SETUP_LOG).display().to_string();
    assert_eq!(
        said,
        serde_json::json!({"version": "1.2.0", "from": RUNNING, "log": log, "all_users": true})
    );
}

#[test]
fn test_a_no_to_the_prompt_leaves_the_app_as_it_was() {
    let scratch = setup_of("1.2.0");
    let world = elevating(RecordingSpawner::new(), |_, _| {
        Err(io::Error::from_raw_os_error(1223))
    });
    let error = start(&scratch, world).unwrap_err();
    assert_eq!(error.problem, UpdateProblem::NoPermission, "{error}");
    assert!(!note(&scratch).exists(), "no update to tell of");
}

/// Its record is an administrator's, and no older updater ever swapped its program.
#[test]
fn test_a_copy_for_all_users_never_catches_up_with_its_own_setup() {
    let scratch = setup_of("1.2.0");
    let updater = updater(&scratch, Arc::new(shared()));
    assert_eq!(updater.build(), Build::Setup);
    assert!(!updater.swapped(RUNNING));
    let error = updater.catch_up(&scratch.download, RUNNING, Reopen::Tray);
    assert_eq!(error.unwrap_err().problem, UpdateProblem::Start);
}

#[test]
fn test_an_app_that_couldnt_be_opened_again_isnt_closed() {
    let scratch = setup_of("1.2.0");
    let spawner = RecordingSpawner::failing(io::ErrorKind::NotFound);
    let error = start(&scratch, elevating(spawner, |_, _| Ok(0))).unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Start, "{error}");
    assert!(!note(&scratch).exists());
    assert!(!scratch.download.with_file_name(REOPENER).exists());
}

/// What the closing app leaves, run on `log`.
fn reopened(world: &TestWorld, log: &Path) -> u8 {
    let program = Path::new(r"C:\Program Files\Bounty Board\app\bounty-board.exe");
    reopen(&[program.into(), log.into(), CLOSING.into()], world)
}

#[test]
fn test_the_app_is_opened_once_the_setups_log_has_ended() {
    let folder = tempfile::tempdir().unwrap();
    let log = folder.path().join(SETUP_LOG);
    fs::write(&log, "Log opened.\nInstalling\nLog closed.\n").unwrap();
    let world = shared();
    assert_eq!(reopened(&world, &log), DONE);
    let [launch] = &world.spawner.starts()[..] else {
        panic!("one start")
    };
    assert!(launch.program.ends_with(EXECUTABLE) && launch.args.is_empty());
    assert!(locked(&world.pauses).is_empty());
    // One still being written is waited for, and one that never came isn't for long.
    fs::write(&log, "Log opened.\n").unwrap();
    let long = shared();
    assert_eq!(reopened(&long, &log), DONE);
    let short = shared();
    assert_eq!(reopened(&short, &folder.path().join("none.log")), DONE);
    let waits = [&long, &short].map(|world| locked(&world.pauses).len());
    assert_eq!(waits, [1200, 60]);
    assert_eq!(short.spawner.starts().len(), 1, "never left closed");
}

#[test]
fn test_an_app_that_never_closed_isnt_opened_and_one_that_cant_be_is_told() {
    let folder = tempfile::tempdir().unwrap();
    let log = folder.path().join(SETUP_LOG);
    fs::write(&log, "Log closed.").unwrap();
    let open = shared().never_quitting();
    assert_eq!(reopened(&open, &log), DONE);
    assert!(open.spawner.starts().is_empty());
    let gone = on(RecordingSpawner::failing(io::ErrorKind::NotFound));
    assert_eq!(reopened(&gone, &log), FAILED);
    assert_eq!(reopen(&["app".into()], &shared()), FAILED);
    let no_process = ["app".into(), "log".into(), "the app".into()];
    assert_eq!(reopen(&no_process, &shared()), FAILED);
}
