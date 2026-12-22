/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:58:45.175884
+ Revised: 	2026/12/22 18:28:16.487867
*/

//! The copy of the Python app's database the hand-over leaves: whole, checked, and never a half-written one.

use super::{cell_tables, fixture_copy, golden, schema_json};
use crate::errors::OpenError;
use crate::migrate::{MIGRATIONS, keep, migrate};
use crate::tests::migrations::rows::{schema, tables};
use crate::tests::{file_in, scratch_folder};
use crate::{Database, HANDOVER_REVISION};
use bounty_board_core::log_capture::logs_at;
use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use tracing::Level;

const BACKUP: &str = "bounty_board.db.0x-backup";
const PART: &str = "bounty_board.db.0x-backup.part";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/python_0015.db")
}

fn read(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn write(path: &Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
}

fn read_only(path: &Path) -> Connection {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The backup holds the Python app's whole database, its Alembic revision included, and nothing is left half-done.
fn assert_backup_is_the_python_app_s(folder: &TempDir) {
    let golden = golden();
    let copy = read_only(&file_in(folder, BACKUP));
    assert_eq!(
        golden["schema"],
        serde_json::Value::Array(schema_json(schema(&copy), ""))
    );
    assert_eq!(cell_tables(&copy, &tables(&copy)), golden["tables"]);
    drop(copy);
    let mut left: Vec<String> = fs::read_dir(folder.path())
        .unwrap_or_else(|error| panic!("{error}"))
        .map(|entry| entry.unwrap_or_else(|error| panic!("{error}")))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains("0x-backup"))
        .collect();
    left.sort();
    assert_eq!(left, [BACKUP]);
}

/// Opens the database at `path`, taking it over; returns what was logged from `level` up.
fn taken_over(path: &Path, level: Level) -> String {
    let (opened, logged) = logs_at(level, || Database::open(path));
    opened.unwrap_or_else(|error| panic!("the hand-over: {error}"));
    logged
}

#[test]
fn golden_the_backup_holds_the_python_app_s_database_row_for_row() {
    let (folder, copy) = fixture_copy();
    let logged = taken_over(&copy, Level::INFO);
    assert!(
        logged.contains("copied the Python app's database"),
        "{logged}"
    );
    assert_backup_is_the_python_app_s(&folder);
}

#[test]
fn unit_a_whole_earlier_copy_of_the_python_app_s_database_is_kept() {
    let (folder, copy) = fixture_copy();
    let backup = file_in(&folder, BACKUP);
    fs::copy(fixture(), &backup).unwrap_or_else(|error| panic!("{error}"));
    // Another table in the live database: a new copy would hold it.
    let live = Connection::open(&copy).unwrap_or_else(|error| panic!("{error}"));
    live.execute_batch("CREATE TABLE later (id INTEGER PRIMARY KEY)")
        .unwrap_or_else(|error| panic!("{error}"));
    drop(live);
    let logged = taken_over(&copy, Level::INFO);
    assert!(logged.contains("kept the earlier copy"), "{logged}");
    assert_eq!(read(&backup), read(&fixture()));
    assert!(!file_in(&folder, PART).exists());
}

/// A copy of the fixture at Alembic revision 0014.
fn at_an_older_revision() -> Vec<u8> {
    let (_folder, copy) = fixture_copy();
    let connection = Connection::open(&copy).unwrap_or_else(|error| panic!("{error}"));
    connection
        .execute_batch(
            "PRAGMA journal_mode=DELETE; UPDATE alembic_version SET version_num = '0014'",
        )
        .unwrap_or_else(|error| panic!("{error}"));
    drop(connection);
    read(&copy)
}

/// The fixture as a killed copy leaves it: its last page never written.
fn truncated() -> Vec<u8> {
    let whole = read(&fixture());
    whole[..whole.len() - 4096].to_vec()
}

/// The fixture with one page of rows overwritten: every page is there, but not every row.
fn damaged() -> Vec<u8> {
    let mut bytes = read(&fixture());
    let last = bytes.len() - 4096;
    bytes[last..].fill(0xAA);
    bytes
}

#[test]
fn regression_an_unusable_earlier_copy_is_replaced() {
    let cases = [
        (
            "not a database",
            b"the first copy".to_vec(),
            "not a database",
        ),
        ("empty", vec![], "not at Alembic revision 0015"),
        ("truncated", truncated(), "malformed"),
        ("damaged", damaged(), "the database backup is unusable"),
        ("older", at_an_older_revision(), "0014"),
    ];
    for (case, bytes, reason) in cases {
        let (folder, copy) = fixture_copy();
        write(&file_in(&folder, BACKUP), &bytes);
        write(&file_in(&folder, &format!("{BACKUP}-journal")), b"");
        let logged = taken_over(&copy, Level::WARN);
        assert!(
            logged.contains("is replaced") && logged.contains(reason),
            "{case}: {logged}"
        );
        assert_backup_is_the_python_app_s(&folder);
    }
}

#[test]
fn regression_what_a_killed_copy_left_is_never_the_backup() {
    let (folder, copy) = fixture_copy();
    write(&file_in(&folder, PART), &truncated());
    write(&file_in(&folder, &format!("{PART}-journal")), b"half");
    let logged = taken_over(&copy, Level::INFO);
    assert!(!logged.contains("kept the earlier copy"), "{logged}");
    assert_backup_is_the_python_app_s(&folder);
}

#[test]
fn unit_a_copy_that_is_not_whole_never_becomes_the_backup() {
    let folder = scratch_folder();
    let (part, backup) = (file_in(&folder, PART), file_in(&folder, BACKUP));
    write(&part, &truncated());
    write(&backup, b"as it was");
    let refused = keep(&part, &backup, HANDOVER_REVISION);
    assert!(refused.is_err(), "{refused:?}");
    write(&part, &at_an_older_revision());
    let refused = keep(&part, &backup, HANDOVER_REVISION);
    assert!(
        matches!(&refused, Err(error @ OpenError::UnusableBackup { .. }) if error.user_message().is_none()),
        "{refused:?}"
    );
    assert_eq!(read(&backup), b"as it was");
}

#[test]
fn unit_a_copy_that_cannot_be_written_stops_the_hand_over_untouched() {
    let (folder, copy) = fixture_copy();
    let mut connection = crate::database::connect(&copy).unwrap_or_else(|error| panic!("{error}"));
    // The copy goes beside the file the hand-over is told of: here, in a folder that doesn't exist.
    let nowhere = file_in(&folder, "missing-folder").join("bounty_board.db");
    let outcome = migrate(&mut connection, &nowhere, MIGRATIONS);
    assert!(matches!(outcome, Err(OpenError::Sqlite(_))), "{outcome:?}");
    assert_untouched(&connection);
}

#[test]
fn unit_a_backup_that_cannot_be_put_in_place_stops_the_hand_over_untouched() {
    // Folders stand where the files go: neither can be deleted as a file.
    for (taken, left) in [(BACKUP, vec![]), (PART, vec!["could not be deleted"])] {
        let (folder, copy) = fixture_copy();
        fs::create_dir(file_in(&folder, taken)).unwrap_or_else(|error| panic!("{error}"));
        let mut connection =
            crate::database::connect(&copy).unwrap_or_else(|error| panic!("{error}"));
        let (outcome, logged) =
            logs_at(Level::WARN, || migrate(&mut connection, &copy, MIGRATIONS));
        assert!(matches!(outcome, Err(OpenError::Backup(_))), "{outcome:?}");
        assert!(left.iter().all(|text| logged.contains(text)), "{logged}");
        assert!(!file_in(&folder, PART).is_file());
        assert_untouched(&connection);
    }
}

fn assert_untouched(connection: &Connection) {
    assert!(tables(connection).contains("alembic_version"));
    assert!(!tables(connection).contains("schema_version"));
}
