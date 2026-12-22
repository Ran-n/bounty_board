/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 21:25:05.111083
+ Revised: 	2026/12/22 18:28:17.206781
*/

//! A person's run on the data folder the last 0.x left (docs/rust-rewrite.md, "Data hand-over"): its database, the
//! settings file of each 0.x since 0.15, its pictures and its log ([`logged::left_by_0x`], the arms for automatic
//! entries of its long-started events dropped). The release build takes the database over in place with every row as
//! the Python app reads it, keeps a whole copy of the 0.x file, the pictures and the log, and reads the settings as
//! Python did; a database a 0.x copy left at an older revision is refused before anything changes, the box asking the
//! person to update that copy first.
//!
//! Each run is in a scratch data folder and profile, every proxy variable pointing at 127.0.0.1:9. The runs of the
//! release build show its window and are opt-in, as `release.rs`'s, on the build named in
//! `BOUNTY_BOARD_RELEASE_TEST_BINARY`; run alone:
//!
//! `cargo test -p bounty-board --test desktop -- --ignored --test-threads=1 handover::`

#[path = "handover/boxed.rs"]
mod boxed;

use super::{
    check::{self, VERSIONS},
    logged,
    release::own_places_only,
};
use bounty_board_settings::{JsonSettingsRepository, SettingsRepository, format::to_value};
use bounty_board_ui_shared::harness::{App, Launch, Seen, TrayEntry, scratch};
use bounty_board_windows::ScratchPc;
use serde_json::Value;
use std::{
    ffi::OsString,
    fs,
    path::Path,
    process::{Child, ExitStatus},
    time::{Duration, Instant},
};

const WAIT: Duration = Duration::from_secs(60);
/// The line the window writes once it is open, unlicensed and in sight.
const LICENCE_SCREEN: &str = "window ready hidden=false licensed=false";
/// What one running copy keeps in its data folder.
const RUNNING: [&str; 2] = ["instance.lock", "instance.port"];
/// What the start says of a database a 0.x copy left at an older revision.
const OLDER: &str =
    "the database is at Alembic revision(s) 0012; only revisions 0013, 0014, 0015 are taken over";

/// The release build `bounty-board-package build` makes.
fn release_build() -> OsString {
    std::env::var_os("BOUNTY_BOARD_RELEASE_TEST_BINARY")
        .expect("BOUNTY_BOARD_RELEASE_TEST_BINARY names the release build")
}

/// `program` started as a person starts it, its profile in `profile`.
fn person(program: impl AsRef<std::ffi::OsStr>, profile: &Path, pc: &ScratchPc) -> Launch {
    Launch::person(program, pc.run())
        .environment("LOCALAPPDATA", profile)
        .environment("APPDATA", profile)
}

/// The 0.x folder in `data` set back to an Alembic revision before the ones taken over, as a copy older than 0.15 leaves it.
fn at_an_older_revision(data: &Path) {
    let connection =
        rusqlite::Connection::open(data.join("bounty_board.db")).expect("the 0.x database");
    connection
        .execute_batch("UPDATE alembic_version SET version_num = '0012'")
        .expect("left by an older 0.x");
}

/// Every file of the data folder `data` with its bytes, the logs and the error output aside (a run adds to those).
fn untouched_files(data: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut pending = vec![data.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(&next).expect("a folder") {
            let path = entry.expect("an entry").path();
            let name = path
                .strip_prefix(data)
                .expect("inside")
                .to_string_lossy()
                .replace('\\', "/");
            if path.is_dir() && name != "logs" {
                pending.push(path);
            } else if path.is_file() && name != "stderr.txt" {
                found.push((name, fs::read(&path).expect("a file")));
            }
        }
    }
    found.sort();
    found
}

/// Every file `before` held in `data` is still there as it was, and the run added only the lock and the port its
/// one running copy keeps (no copy of the database aside).
fn assert_nothing_changed(data: &Path, before: &[(String, Vec<u8>)]) {
    let after = untouched_files(data);
    let names = |files: &[(String, Vec<u8>)]| {
        files
            .iter()
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>()
    };
    let kept: Vec<_> = after
        .iter()
        .filter(|(name, _)| !RUNNING.contains(&name.as_str()))
        .cloned()
        .collect();
    assert_eq!(
        names(&kept),
        names(before),
        "the run added or removed files"
    );
    assert!(kept == before, "nothing in the data folder changed");
}

/// Wait for `child` to end on its own.
fn ended(mut child: Child) -> ExitStatus {
    let since = Instant::now();
    loop {
        if let Some(status) = child.try_wait().expect("its state") {
            return status;
        }
        if since.elapsed() > WAIT {
            child.kill().expect("ended by the test");
            child.wait().expect("ended");
            panic!("process {} still ran after {WAIT:?}", child.id());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn entry_point_a_person_run_refuses_a_0x_database_at_an_older_revision_and_changes_nothing() {
    let (pc, home, profile) = (ScratchPc::new(), scratch(), scratch());
    logged::left_by_0x(home.path(), VERSIONS[5]);
    at_an_older_revision(home.path());
    let before = untouched_files(home.path());
    let mut command =
        person(env!("CARGO_BIN_EXE_bounty-board"), profile.path(), &pc).on(home.path());
    let status = ended(command.spawn().expect("it starts"));
    assert_eq!(status.code(), Some(1));
    let said = fs::read_to_string(home.path().join("stderr.txt")).expect("its error output");
    assert!(
        said.contains(&format!("Bounty Board couldn't start: {OLDER}")),
        "{said}"
    );
    let log = fs::read_to_string(home.path().join("logs/bounty_board.log")).expect("the log");
    let old = fs::read_to_string(check::data_fixture().join("logs/bounty_board.log"))
        .expect("the 0.x log");
    let run = log
        .strip_prefix(old.as_str())
        .unwrap_or_else(|| panic!("the 0.x log goes on: {log}"));
    assert!(
        run.contains("not 0013, 0014, 0015: refused") && !run.contains("Bounty Board started"),
        "{run}"
    );
    assert_nothing_changed(home.path(), &before);
}

/// The release build started as a person on the 0.x folder in `home`, once its licence screen is in sight.
fn on_the_licence_screen(home: tempfile::TempDir, profile: &Path, pc: &ScratchPc) -> App {
    let app = App::start_in(home, person(release_build(), profile, pc));
    app.wait_for_log(LICENCE_SCREEN);
    app.window();
    app.wait_until(Seen::Shown);
    app
}

/// The run on `data` ended through every shutdown step, with no error said after the 0.x copy's.
fn ended_well(data: &Path) {
    let read = |name: &str| fs::read_to_string(data.join("logs").join(name)).expect("a log");
    let log = read("bounty_board.log");
    own_places_only(&log);
    assert!(
        log.contains("resources released") && log.contains("Bounty Board stopped after "),
        "{log}"
    );
    let old = fs::read_to_string(check::data_fixture().join("logs/bounty_board-errors.log"))
        .expect("0.x errors");
    let errors = read("bounty_board-errors.log");
    let new = errors
        .strip_prefix(old.as_str())
        .unwrap_or_else(|| panic!("the 0.x errors kept: {errors}"));
    assert!(!new.contains("[ERROR"), "{new}\nthe log:\n{log}");
}

/// The settings the app saved in `data` are the ones the Python app read from `version`'s file, but for where the
/// window was (saved as the window closed).
fn settings_kept(data: &Path, version: &str) {
    let golden: Value =
        serde_json::from_str(include_str!("../../goldens/handover_settings.json")).expect("JSON");
    let repo = JsonSettingsRepository::open(data.join("settings.json"));
    assert_eq!(repo.load_error(), "", "{version}");
    let mut saved = to_value(&repo.current());
    let mut python = golden[version]["loaded"].clone();
    for value in [&mut saved, &mut python] {
        value["view"]["window"] = Value::Null;
    }
    assert_eq!(saved, python, "{version}");
}

#[test]
#[ignore = "release: shows the window of the build in BOUNTY_BOARD_RELEASE_TEST_BINARY; run alone"]
fn release_a_persons_run_takes_over_the_data_folder_of_every_0x_since_0_15() {
    for version in VERSIONS {
        let (pc, home, profile) = (ScratchPc::new(), scratch(), scratch());
        logged::left_by_0x(home.path(), version);
        let mut app = on_the_licence_screen(home, profile.path(), &pc);
        // The 0.x settings close the window to the tray: the tray's Quit ends the run.
        app.tray().choose(TrayEntry::Quit);
        assert!(app.exit().success(), "{version}");
        ended_well(app.home());
        logged::assert_taken_over(app.home());
        settings_kept(app.home(), version);
    }
}

/// The settings of the 0.x folder in `data`, the window's cross now quitting the app.
fn cross_quits(data: &Path) {
    let path = data.join("settings.json");
    let mut settings: Value =
        serde_json::from_slice(&fs::read(&path).expect("the settings")).expect("JSON");
    settings["close_to_tray"] = Value::Bool(false);
    fs::write(
        &path,
        serde_json::to_string_pretty(&settings).expect("JSON"),
    )
    .expect("the settings");
}

#[test]
#[ignore = "release: shows the window of the build in BOUNTY_BOARD_RELEASE_TEST_BINARY; run alone"]
fn release_the_next_run_on_a_folder_taken_over_opens_it_as_its_own() {
    let (pc, home, profile) = (ScratchPc::new(), scratch(), scratch());
    logged::left_by_0x(home.path(), VERSIONS[5]);
    cross_quits(home.path());
    let home = on_the_licence_screen(home, profile.path(), &pc).close_and_keep();
    let home = on_the_licence_screen(home, profile.path(), &pc).close_and_keep();
    ended_well(home.path());
    let log = fs::read_to_string(home.path().join("logs/bounty_board.log")).expect("the log");
    assert_eq!(log.matches(check::TAKEN_OVER).count(), 1, "{log}");
    assert_eq!(
        log.matches("database schema up to date").count(),
        2,
        "{log}"
    );
    logged::assert_taken_over(home.path());
}

#[test]
#[ignore = "release: shows the box of the build in BOUNTY_BOARD_RELEASE_TEST_BINARY; run alone"]
fn release_a_persons_run_on_an_older_0x_revision_asks_in_a_box_to_update_0x_first() {
    let (pc, home, profile) = (ScratchPc::new(), scratch(), scratch());
    logged::left_by_0x(home.path(), VERSIONS[5]);
    at_an_older_revision(home.path());
    let before = untouched_files(home.path());
    let run = boxed::Unread::start(&release_build(), home.path(), profile.path(), &pc);
    let said = run.box_text();
    bounty_board::start::pc::speak_the_systems(&bounty_board::start::pc::system_tag());
    assert_eq!(said, bounty_board_i18n::t("startup.database_older"));
    assert_eq!(run.answered(), 1);
    assert_nothing_changed(home.path(), &before);
    let log = fs::read_to_string(home.path().join("logs/bounty_board.log")).expect("the log");
    assert!(log.contains("not 0013, 0014, 0015: refused"), "{log}");
}
