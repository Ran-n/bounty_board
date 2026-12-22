/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:16.660072
+ Revised: 	2026/12/22 18:28:16.396878
*/

//! The hand-over: a database the Python app made at its last revision (`fixtures/python_0015.db`, built by
//! `scripts/goldens/c1_fixture.py` from demo data) opens here with every row and every repository answer as the
//! Python app read them (`goldens/python_0015.json`, written by `scripts/goldens/c1.py`); one left at 0013 or 0014
//! is taken over as the same database (`older.rs`); any other revision is refused untouched.

mod backup;
mod older;
mod reads;

use super::migrations::rows::{as_the_python_app_left_it, schema, tables};
use super::{Scratch, file_in, scratch_folder};
use crate::database::connect;
use crate::errors::OpenError;
use crate::migrate::{MIGRATIONS, migrate};
use crate::{Database, HANDOVER_REVISION, SCHEMA_VERSION};
use bounty_board_core::log_capture::logs_at;
use rusqlite::Connection;
use rusqlite::types::Value as Sql;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use tracing::Level;

fn golden() -> Value {
    serde_json::from_str(include_str!("../../goldens/python_0015.json"))
        .unwrap_or_else(|error| panic!("the golden: {error}"))
}

/// A copy of the fixture in a scratch folder (opening it changes it, and WAL files go beside it).
fn fixture_copy() -> (TempDir, PathBuf) {
    let folder = scratch_folder();
    let copy = file_in(&folder, "bounty_board.db");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/python_0015.db");
    std::fs::copy(&fixture, &copy).unwrap_or_else(|error| panic!("{}: {error}", fixture.display()));
    (folder, copy)
}

/// The schema as the golden lists it, without the version table of `skip`.
fn schema_json(rows: Vec<(String, String, String, Option<String>)>, skip: &str) -> Vec<Value> {
    rows.into_iter()
        .filter(|(_, _, table, _)| table != skip)
        .map(|(kind, name, table, sql)| json!([kind, name, table, sql]))
        .collect()
}

fn cell(value: Sql) -> Value {
    match value {
        Sql::Null => Value::Null,
        Sql::Integer(n) => json!(n),
        Sql::Real(x) => json!(x),
        Sql::Text(text) => json!(text),
        Sql::Blob(bytes) => panic!("no column holds bytes: {bytes:?}"),
    }
}

/// Every row of `table` as SQLite returns it, with its column names.
fn table_json(connection: &Connection, table: &str) -> Value {
    let sql = format!("SELECT * FROM \"{table}\" ORDER BY rowid");
    let mut statement = connection
        .prepare(&sql)
        .unwrap_or_else(|error| panic!("{error}"));
    let columns: Vec<String> = statement.column_names().map(str::to_owned).collect();
    let width = columns.len();
    let rows: Vec<Value> = statement
        .query_map([], |row| {
            (0..width)
                .map(|i| row.get::<_, Sql>(i).map(cell))
                .collect::<rusqlite::Result<Vec<_>>>()
        })
        .unwrap_or_else(|error| panic!("{error}"))
        .map(|row| Value::Array(row.unwrap_or_else(|error| panic!("{error}"))))
        .collect();
    json!({ "columns": columns, "rows": rows })
}

/// Every row of `tables`, by table, as the golden lists them.
fn cell_tables(connection: &Connection, tables: &BTreeSet<String>) -> Value {
    tables
        .iter()
        .map(|table| (table.clone(), table_json(connection, table)))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

#[test]
fn golden_the_python_app_s_database_is_taken_over_row_for_row() {
    let golden = golden();
    assert_eq!(golden["revision"], HANDOVER_REVISION);
    let (folder, copy) = fixture_copy();
    let (opened, logged) = logs_at(Level::INFO, || Database::open(&copy));
    let db = opened.unwrap_or_else(|error| panic!("the hand-over: {error}"));
    assert!(
        logged.contains("taken over from the Python app at Alembic revision 0015"),
        "{logged}"
    );
    assert!(file_in(&folder, "bounty_board.db.0x-backup").is_file());
    let connection = connect(&copy).unwrap_or_else(|error| panic!("{error}"));
    let found = tables(&connection);
    assert!(!found.contains("alembic_version") && found.contains("schema_version"));
    let version: i64 = connection
        .query_row("SELECT version FROM schema_version", [], |row| row.get(0))
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(version, SCHEMA_VERSION);
    let expected_schema: Vec<Value> = golden["schema"]
        .as_array()
        .unwrap_or_else(|| panic!("a schema"))
        .iter()
        .filter(|row| row[2] != "alembic_version")
        .cloned()
        .collect();
    assert_eq!(
        schema_json(schema(&connection), "schema_version"),
        expected_schema
    );
    let python_tables = golden["tables"]
        .as_object()
        .unwrap_or_else(|| panic!("tables"));
    for (table, rows) in python_tables
        .iter()
        .filter(|(t, _)| *t != "alembic_version")
    {
        assert_eq!(&table_json(&connection, table), rows, "table {table}");
    }
    assert_eq!(found.len(), python_tables.len(), "{found:?}");
    reads::assert_reads_as_python(&db, &golden["reads"]);
}

#[test]
fn test_the_tables_match_the_models() {
    // A database this app creates is the one the Python app left at its last revision, statement for statement.
    let scratch = Scratch::new();
    let expected: Vec<Value> = golden()["schema"]
        .as_array()
        .unwrap_or_else(|| panic!("a schema"))
        .iter()
        .filter(|row| row[2] != "alembic_version")
        .cloned()
        .collect();
    assert_eq!(
        schema_json(schema(&scratch.raw()), "schema_version"),
        expected
    );
}

#[test]
fn test_the_heads_read_from_the_files_are_alembics() {
    // While the Python app is on the branch, its last migration is the one this app takes over from.
    let versions = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../src/bounty_board/adapters/sqlite/migrations/versions");
    let Ok(entries) = std::fs::read_dir(&versions) else {
        return; // the Python app is gone (after 1.0): nothing to compare with
    };
    let mut revisions = Vec::new();
    let mut parents = Vec::new();
    for entry in entries
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "py"))
    {
        let text = std::fs::read_to_string(entry.path()).unwrap_or_else(|error| panic!("{error}"));
        for line in text.lines() {
            let quoted = || line.split(['"', '\'']).nth(1).map(str::to_owned);
            if line.starts_with("revision") {
                revisions.extend(quoted());
            } else if line.starts_with("down_revision") {
                parents.extend(quoted());
            }
        }
    }
    let heads: Vec<&String> = revisions.iter().filter(|r| !parents.contains(r)).collect();
    assert_eq!(heads, vec![HANDOVER_REVISION]);
}

/// A database in a scratch folder as the Python app leaves it, its Alembic table holding `revisions`.
fn left_by_python_at(revisions: &[String]) -> (TempDir, PathBuf, Connection) {
    let folder = scratch_folder();
    let path = file_in(&folder, "bounty_board.db");
    let mut connection = connect(&path).unwrap_or_else(|error| panic!("{error}"));
    migrate(&mut connection, &path, MIGRATIONS).unwrap_or_else(|error| panic!("{error}"));
    as_the_python_app_left_it(&connection, "x");
    connection
        .execute_batch("DELETE FROM alembic_version")
        .unwrap_or_else(|error| panic!("{error}"));
    for revision in revisions {
        connection
            .execute(
                "INSERT INTO alembic_version (version_num) VALUES (?1)",
                [revision],
            )
            .unwrap_or_else(|error| panic!("{error}"));
    }
    (folder, path, connection)
}

#[test]
fn regression_every_other_python_revision_is_refused_untouched() {
    let others = ["0001", "0007", "0012", "0016"].map(|r| vec![r.to_owned()]);
    let cases = others.into_iter().chain([
        vec![],
        vec!["0014".to_owned(), HANDOVER_REVISION.to_owned()],
    ]);
    for revisions in cases {
        let (folder, path, connection) = left_by_python_at(&revisions);
        let before = schema(&connection);
        let (refused, logged) = logs_at(Level::ERROR, || Database::open(&path));
        let error = refused.expect_err("only the revisions 0013 to 0015 are taken over");
        let shown = if revisions.is_empty() {
            "none".to_owned()
        } else {
            revisions.join(", ")
        };
        assert!(
            matches!(&error, OpenError::PythonRevision { revisions } if *revisions == shown),
            "{error:?}"
        );
        assert!(
            error
                .to_string()
                .contains(&format!("Alembic revision(s) {shown};")),
            "{error}"
        );
        assert_eq!(
            error.user_message(),
            Some(bounty_board_i18n::t("startup.database_older"))
        );
        assert!(logged.contains("refused"), "{logged}");
        assert_eq!(schema(&connection), before);
        assert!(!file_in(&folder, "bounty_board.db.0x-backup").exists());
    }
}
