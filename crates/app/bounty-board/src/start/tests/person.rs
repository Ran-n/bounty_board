/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 16:32:55.104510
+ Revised: 	2026/12/22 18:28:17.273808
*/

//! A person's start on the real adapters, which reach this computer only here ([`crate::composition::nowhere`]): the
//! use cases are built, and a build or a data folder that fails is told the person in words they can read.

use super::told::{spoken_after, telling_as, unopened};
use crate::{
    composition::{self, Reach, nowhere, scratch},
    failure::{Failure, tests::Recorded},
    one_language::language_alone,
    paths::{DataFolder, Places},
    start::{Real, World, start_failed},
};
use bounty_board_ui_workspace::Runner;
use std::sync::Arc;

/// The language and the system's language before a test changes them, put back when it ends.
pub(super) struct Spoken {
    before: (&'static str, &'static str),
}

impl Spoken {
    pub(super) fn now() -> Self {
        Self {
            before: (
                bounty_board_i18n::system_language(),
                bounty_board_i18n::language(),
            ),
        }
    }
}

impl Drop for Spoken {
    fn drop(&mut self) {
        bounty_board_i18n::configure(Some(self.before.0));
        bounty_board_i18n::choose(self.before.1);
    }
}

/// A person's world on `folder`, reaching out as `reach` says, telling in `error_box`.
pub(super) fn persons(folder: &DataFolder, reach: Reach, error_box: &Arc<Recorded>) -> Real {
    telling_as(Runner::Person, folder.root(), error_box).reaching(reach)
}

/// A language that isn't the system's.
pub(super) fn not_the_systems() -> &'static str {
    crate::start::real::pc::speak_the_systems(&crate::start::real::pc::system_tag());
    if bounty_board_i18n::language() == "ja" {
        "es"
    } else {
        "ja"
    }
}

#[test]
fn entry_point_a_persons_run_builds_the_real_adapters() {
    // The start refused a person's run ("not built yet"): the app could only run behind --test-driver.
    let _alone = language_alone();
    let _spoken = Spoken::now();
    let other = not_the_systems();
    let (_scratch, folder) = scratch();
    let error_box = Arc::new(Recorded::default());
    let mut real = persons(&folder, nowhere(), &error_box);
    real.build().expect("built on the real adapters");
    let services = real.built().expect("the use cases are held for the window");
    assert!(
        folder.database().exists(),
        "the person's database is opened"
    );
    composition::close(services);
    let failure = Failure::start("Bounty Board couldn't open its window: no display");
    let (spoken, shown) = spoken_after(real, &failure, other, &error_box);
    assert_eq!(
        spoken, other,
        "once built, a failure is told in the settings' language"
    );
    bounty_board_i18n::choose(other);
    assert_eq!(shown, [start_failed(&folder.logs())]);
}

#[test]
fn regression_a_persons_database_from_a_newer_version_is_told_as_such() {
    let _alone = language_alone();
    let _spoken = Spoken::now();
    let other = not_the_systems();
    let system = bounty_board_i18n::language();
    let (_scratch, folder) = scratch();
    drop(bounty_board_database::Database::open(folder.database()).expect("a database"));
    rusqlite::Connection::open(folder.database())
        .and_then(|raw| raw.execute_batch("UPDATE schema_version SET version = 9999"))
        .expect("a newer version upgraded it");
    let error_box = Arc::new(Recorded::default());
    let mut real = persons(&folder, nowhere(), &error_box);
    bounty_board_i18n::choose(other);
    let failure = real.build().expect_err("refused");
    assert_eq!(
        bounty_board_i18n::language(),
        system,
        "the settings weren't read: the system's language"
    );
    assert_eq!(
        failure.told,
        Some(bounty_board_i18n::t("startup.database_newer"))
    );
    assert!(
        failure.reason.starts_with("Bounty Board couldn't start: "),
        "{failure:?}"
    );
    assert!(real.built().is_none());
}

#[test]
fn test_a_persons_adapters_that_cannot_be_made_name_the_log() {
    let _alone = language_alone();
    let _spoken = Spoken::now();
    let (_scratch, folder) = scratch();
    let reach = Reach {
        licence_server: "http://licence.test".to_owned(),
        ..nowhere()
    };
    let error_box = Arc::new(Recorded::default());
    let mut real = persons(&folder, reach, &error_box);
    let failure = real.build().expect_err("refused");
    assert_eq!(failure.told, None, "only the log says why: {failure:?}");
    assert!(
        failure.reason.starts_with("Bounty Board couldn't start: ")
            && failure.reason.contains("http://licence.test"),
        "{failure:?}"
    );
    real.tell(&failure);
    assert_eq!(error_box.shown(), [start_failed(&folder.logs())]);
}

/// A data folder that couldn't be used, or a log that couldn't be opened, was told in English whatever the system's
/// language: the reason meant for the log was all the box had.
#[test]
fn regression_a_data_folder_that_cannot_be_used_is_told_in_the_systems_language() {
    let _alone = language_alone();
    let _spoken = Spoken::now();
    let other = not_the_systems();
    let system = bounty_board_i18n::language();
    let (_scratch, folder) = scratch();
    let error_box = Arc::new(Recorded::default());
    let mut real = telling_as(Runner::Person, folder.root(), &error_box);
    bounty_board_i18n::choose(other);
    let reason = "Access is denied. (os error 5)";
    let failure = real.unusable(format!("its data folder can't be used ({reason})"), &reason);
    assert_eq!(bounty_board_i18n::language(), system);
    let told = bounty_board_i18n::t_with("startup.no_data_folder", &[("reason", &reason)]);
    assert_eq!(failure.told.as_deref(), Some(told.as_str()));
    assert!(
        told.contains(reason) && told.contains("Bounty Board"),
        "{told}"
    );
    real.tell(&failure);
    assert_eq!(error_box.shown(), [told]);
}

/// A person's start in `places` whose log can't be opened, in a language other than the system's: what the box said,
/// and the reason the start failed for.
fn opened_in(places: Places) -> (Vec<String>, String) {
    let other = not_the_systems();
    let system = bounty_board_i18n::language();
    let error_box = Arc::new(Recorded::default());
    let mut real = unopened(Runner::Person, &error_box).looking_in(places);
    bounty_board_i18n::choose(other);
    let failure = real.open_log().expect_err("refused");
    assert_eq!(
        bounty_board_i18n::language(),
        system,
        "nothing was read yet: the system's language"
    );
    real.tell(&failure);
    let shown = error_box.shown();
    assert!(
        !shown.contains(&failure.reason),
        "the log's words are not the box's: {shown:?}"
    );
    (shown, failure.reason)
}

/// The box `shown` holds the words of `startup.no_data_folder`, in the language spoken now, around why.
fn told_the_folder_is_unusable(shown: &[String]) {
    let [told] = shown else {
        panic!("one box: {shown:?}")
    };
    let words = bounty_board_i18n::t_with("startup.no_data_folder", &[("reason", &"\u{1}")]);
    let (before, after) = words
        .split_once('\u{1}')
        .expect("the text names the reason");
    assert!(
        told.starts_with(before) && told.ends_with(after) && told.len() > words.len(),
        "{told}"
    );
}

/// The places of a person's run in `scratch`, the data folder `named`.
fn places_naming(scratch: &tempfile::TempDir, named: &std::path::Path) -> Places {
    Places {
        named: Some(named.as_os_str().to_owned()),
        local: Some(scratch.path().join("profile").into_os_string()),
        home: None,
    }
}

#[test]
fn regression_a_data_folder_the_start_cannot_make_is_told_in_the_systems_language() {
    // The start's own mapping: told nothing, the box showed the English reason meant for the log.
    let _alone = language_alone();
    let _spoken = Spoken::now();
    let (scratch, _folder) = scratch();
    let taken = scratch.path().join("a file");
    std::fs::write(&taken, "not a folder").expect("a file");
    let (shown, reason) = opened_in(places_naming(&scratch, &taken));
    told_the_folder_is_unusable(&shown);
    assert!(
        reason.starts_with("Bounty Board can't start: its data folder can't be used (")
            && !reason.contains("no per-user data folder"),
        "{reason}"
    );
}

#[test]
fn regression_a_log_the_start_cannot_open_is_told_in_the_systems_language() {
    let _alone = language_alone();
    let _spoken = Spoken::now();
    let (scratch, folder) = scratch();
    std::fs::write(folder.logs(), "not a folder").expect("a file where the logs go");
    let (shown, reason) = opened_in(places_naming(&scratch, folder.root()));
    told_the_folder_is_unusable(&shown);
    assert!(
        reason.starts_with("Bounty Board couldn't open its log: "),
        "{reason}"
    );
}

/// The database a 0.x copy left at an Alembic revision before the ones taken over (here 0012, before 0.15): the start refuses it before
/// anything changes, and the box asks the person, in the system's language, to update that 0.x copy and open it
/// first (docs/rust-rewrite.md, "Data hand-over").
#[test]
fn regression_a_persons_0x_database_at_an_older_revision_is_told_to_update_0x_first() {
    let _alone = language_alone();
    let _spoken = Spoken::now();
    let other = not_the_systems();
    let system = bounty_board_i18n::language();
    let (_scratch, folder) = scratch();
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../platform/database/fixtures/python_0015.db"
    );
    std::fs::copy(fixture, folder.database()).expect("the 0.x database");
    rusqlite::Connection::open(folder.database())
        .and_then(|raw| raw.execute_batch("UPDATE alembic_version SET version_num = '0012'"))
        .expect("left by an older 0.x");
    let left = std::fs::read(folder.database()).expect("the 0.x file");
    let error_box = Arc::new(Recorded::default());
    let mut real = persons(&folder, nowhere(), &error_box);
    bounty_board_i18n::choose(other);
    let failure = real.build().expect_err("refused");
    assert_eq!(
        bounty_board_i18n::language(),
        system,
        "the settings weren't read"
    );
    let told = bounty_board_i18n::t("startup.database_older");
    assert_eq!(failure.told.as_deref(), Some(told.as_str()));
    assert!(
        failure.reason.contains("Alembic revision(s) 0012;"),
        "{failure:?}"
    );
    real.tell(&failure);
    assert_eq!(error_box.shown(), [told]);
    assert_eq!(
        std::fs::read(folder.database()).expect("still there"),
        left,
        "left as it was"
    );
    assert!(!folder.root().join("bounty_board.db.0x-backup").exists());
    assert!(real.built().is_none());
}

/// A copy older than 0.15 leaves its data before the revisions taken over: the box names the last 0.x release, which
/// takes it on (a 0.15 to 0.18 copy, updated straight to 1.0, is taken over at 0013 and never shown this box).
#[test]
fn regression_the_older_data_box_names_the_last_0x_release_in_every_language() {
    let _alone = language_alone();
    let _spoken = Spoken::now();
    let release = "https://github.com/Ran-n/bounty_board/releases/tag/v0.19.0";
    for (code, _) in bounty_board_i18n::LANGUAGES {
        bounty_board_i18n::choose(code);
        let told = bounty_board_i18n::t("startup.database_older");
        assert!(
            told.contains(release) && told.contains("Bounty Board 0.19.0"),
            "{code}: {told}"
        );
    }
}
