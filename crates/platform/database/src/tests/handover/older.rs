/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:23:19.057243
+ Revised: 	2026/12/22 18:41:07.823009
*/

//! The hand-over of a database the Python app left before its last revision: at 0013 (every 0.x with an updater
//! before 0.19) or 0014, made from the fixture by dropping what the later revisions created. It is taken over as the
//! same database a 0015 one is, the later revisions' tables there and empty.

use super::{fixture_copy, table_json};
use crate::database::connect;
use crate::migrate::{LATER_REVISIONS, catch_up};
use crate::tests::file_in;
use crate::tests::migrations::rows::{schema, tables};
use crate::{Database, HANDOVER_REVISION, SCHEMA_VERSION, TAKEN_OVER_REVISIONS};
use bounty_board_core::log_capture::logs_at;
use rusqlite::Connection;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use tracing::Level;

/// The schema as SQLite keeps it: type, name, table and SQL of each object.
type Schema = Vec<(String, String, String, Option<String>)>;

/// The revisions before the last one that are taken over.
const OLDER: [&str; 2] = ["0013", "0014"];

/// The tables the revisions after `revision` create, in the order they create them.
fn added_after(revision: &str) -> Vec<String> {
    catch_up(revision)
        .flat_map(str::lines)
        .filter_map(|line| line.strip_prefix("CREATE TABLE "))
        .filter_map(|rest| rest.split_whitespace().next())
        .map(str::to_owned)
        .collect()
}

/// The fixture in a scratch folder as the Python app left it at `revision`: the later revisions' tables (and so
/// their indexes) dropped, the last created first, and Alembic's table naming `revision`.
fn left_at(revision: &str) -> (TempDir, PathBuf) {
    let (folder, copy) = fixture_copy();
    let connection = Connection::open(&copy).unwrap_or_else(|error| panic!("{error}"));
    for table in added_after(revision).iter().rev() {
        connection
            .execute_batch(&format!("DROP TABLE {table}"))
            .unwrap_or_else(|error| panic!("{table}: {error}"));
    }
    connection
        .execute("UPDATE alembic_version SET version_num = ?1", [revision])
        .unwrap_or_else(|error| panic!("{error}"));
    (folder, copy)
}

/// Opens the database at `path`, taking it over; what was logged.
fn taken_over(path: &Path) -> String {
    let (opened, logged) = logs_at(Level::INFO, || Database::open(path));
    opened.unwrap_or_else(|error| panic!("the hand-over: {error}; {logged}"));
    logged
}

/// Every row of every table at `path`, by table.
fn every_row(path: &Path) -> Vec<(String, Value)> {
    let connection = connect(path).unwrap_or_else(|error| panic!("{error}"));
    let names = tables(&connection);
    names
        .into_iter()
        .map(|table| (table.clone(), table_json(&connection, &table)))
        .collect()
}

/// The schema at `path`, as SQLite keeps it.
fn schema_at(path: &Path) -> Schema {
    schema(&connect(path).unwrap_or_else(|error| panic!("{error}")))
}

/// What a 0015 database is once taken over: its schema and its rows.
fn the_last_revision_taken_over() -> (Schema, Vec<(String, Value)>) {
    let (_folder, copy) = fixture_copy();
    taken_over(&copy);
    (schema_at(&copy), every_row(&copy))
}

/// `rows` with the tables of `emptied` holding no rows.
fn without_rows_of(rows: Vec<(String, Value)>, emptied: &[String]) -> Vec<(String, Value)> {
    rows.into_iter()
        .map(|(table, mut found)| {
            if emptied.contains(&table) {
                found["rows"] = Value::Array(Vec::new());
            }
            (table, found)
        })
        .collect()
}

/// The Alembic revision the backup beside `copy` was left at.
fn backup_revision(folder: &TempDir) -> String {
    let backup = Connection::open(file_in(folder, "bounty_board.db.0x-backup"))
        .unwrap_or_else(|error| panic!("{error}"));
    backup
        .query_row("SELECT version_num FROM alembic_version", [], |row| {
            row.get(0)
        })
        .unwrap_or_else(|error| panic!("{error}"))
}

#[test]
fn golden_a_database_at_0013_or_0014_is_taken_over_as_the_same_0015_one_row_for_row() {
    let (schema_0015, rows_0015) = the_last_revision_taken_over();
    for revision in OLDER {
        let (folder, copy) = left_at(revision);
        let logged = taken_over(&copy);
        let brought =
            format!("database at Alembic revision {revision} brought to {HANDOVER_REVISION}");
        assert!(logged.contains(&brought), "{revision}: {logged}");
        assert!(
            logged.contains(
                "taken over from the Python app at Alembic revision 0015 as schema version 1"
            ),
            "{revision}: {logged}"
        );
        assert_eq!(schema_at(&copy), schema_0015, "{revision}: the schema");
        let expected = without_rows_of(rows_0015.clone(), &added_after(revision));
        assert_eq!(every_row(&copy), expected, "{revision}: the rows");
        assert_eq!(
            backup_revision(&folder),
            revision,
            "the backup is the database as it was"
        );
    }
}

#[test]
fn regression_a_0_15_to_0_18_copy_updated_straight_to_1_0_opens_its_data_instead_of_being_stranded()
{
    // A 0.x copy's updater sees only the newest release: 0.15 to 0.18 left their database at 0013 and update
    // straight to this app, which refused it ("update 0.x first") although no 0.x could then be updated to.
    let (_folder, copy) = left_at("0013");
    taken_over(&copy);
    let (reopened, logged) = logs_at(Level::INFO, || Database::open(&copy));
    reopened.unwrap_or_else(|error| panic!("the second start: {error}"));
    assert!(logged.contains("database schema up to date"), "{logged}");
    let connection = connect(&copy).unwrap_or_else(|error| panic!("{error}"));
    let version: i64 = connection
        .query_row("SELECT version FROM schema_version", [], |row| row.get(0))
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(version, SCHEMA_VERSION);
    connection
        .execute_batch("INSERT INTO auto_entry_skip (player_id, store_event_id) SELECT player.id, store_event.id FROM player, store_event LIMIT 1")
        .unwrap_or_else(|error| panic!("the tables 0015 added are usable: {error}"));
}

#[test]
fn unit_the_later_revisions_are_the_end_of_the_schema_statement_for_statement() {
    let schema = include_str!("../../schema.sql").replace("\r\n", "\n");
    let statements: Vec<String> = LATER_REVISIONS
        .iter()
        .map(|(revision, sql)| {
            let sql = sql.replace("\r\n", "\n");
            let start = sql
                .find("CREATE ")
                .unwrap_or_else(|| panic!("{revision} creates something"));
            sql[start..].to_owned()
        })
        .collect();
    assert!(schema.ends_with(&statements.join("\n")), "{statements:?}");
    let revisions: Vec<&str> = LATER_REVISIONS
        .iter()
        .map(|(revision, _)| *revision)
        .collect();
    assert_eq!(revisions, TAKEN_OVER_REVISIONS[1..]);
    let steps = TAKEN_OVER_REVISIONS.map(|revision| catch_up(revision).count());
    assert_eq!(steps, [2, 1, 0]);
}

#[test]
fn unit_each_later_revision_adds_its_own_tables() {
    let added: Vec<BTreeSet<String>> = OLDER
        .map(|revision| added_after(revision).into_iter().collect())
        .to_vec();
    let rules = [
        "auto_entry_rule",
        "auto_entry_rule_day",
        "auto_entry_rule_kind",
        "auto_entry_skip",
    ];
    assert_eq!(added[1], rules.map(str::to_owned).into_iter().collect());
    let mut with_arms = added[1].clone();
    with_arms.insert("auto_entry".to_owned());
    assert_eq!(added[0], with_arms);
    assert!(added_after(HANDOVER_REVISION).is_empty());
}

#[test]
fn unit_a_whole_earlier_copy_at_the_same_older_revision_is_kept() {
    let (folder, copy) = left_at("0013");
    let backup = file_in(&folder, "bounty_board.db.0x-backup");
    std::fs::copy(&copy, &backup).unwrap_or_else(|error| panic!("{error}"));
    let logged = taken_over(&copy);
    assert!(logged.contains("kept the earlier copy"), "{logged}");
    assert_eq!(backup_revision(&folder), "0013");
}
