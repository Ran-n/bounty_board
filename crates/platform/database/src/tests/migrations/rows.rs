/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:16.715060
+ Revised: 	2026/12/16 04:46:16.715060
*/

//! Looking into a database file the way the migration tests need: its tables, schema and counts, and one row in
//! every table (Python's `_one_row_everywhere`).

use rusqlite::Connection;
use rusqlite::types::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const VENUE: &str = "Porto, Portugal";

/// The app's tables (SQLite's own and the version tables left out).
pub(crate) fn tables(connection: &Connection) -> BTreeSet<String> {
    strings(
        connection,
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite%'",
    )
    .into_iter()
    .collect()
}

/// Every schema entry: type, name, table, SQL.
pub(crate) fn schema(connection: &Connection) -> Vec<(String, String, String, Option<String>)> {
    let mut statement = connection
        .prepare("SELECT type, name, tbl_name, sql FROM sqlite_master ORDER BY type, name")
        .unwrap_or_else(|error| panic!("{error}"));
    let rows = statement
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .unwrap_or_else(|error| panic!("{error}"));
    rows.collect::<rusqlite::Result<_>>()
        .unwrap_or_else(|error| panic!("{error}"))
}

pub(crate) fn strings(connection: &Connection, sql: &str) -> Vec<String> {
    let mut statement = connection
        .prepare(sql)
        .unwrap_or_else(|error| panic!("{sql}: {error}"));
    let rows = statement
        .query_map([], |row| row.get(0))
        .unwrap_or_else(|error| panic!("{sql}: {error}"));
    rows.collect::<rusqlite::Result<_>>()
        .unwrap_or_else(|error| panic!("{sql}: {error}"))
}

pub(crate) fn count(connection: &Connection, sql: &str) -> i64 {
    connection
        .query_row(sql, [], |row| row.get(0))
        .unwrap_or_else(|error| panic!("{sql}: {error}"))
}

pub(crate) fn version(connection: &Connection) -> i64 {
    count(connection, "SELECT version FROM schema_version")
}

/// A venue, as the Python test stored one from the first revision on.
pub(crate) fn put_venue(connection: &Connection) {
    connection
        .execute(
            "INSERT INTO venue_location (query, latitude, longitude, looked_up_at) VALUES (?1, 41.15, -8.61, ?2)",
            [VENUE, "2026-10-04 10:00:00"],
        )
        .unwrap_or_else(|error| panic!("{error}"));
}

/// The database as the Python app leaves it at `revision`: Alembic's table instead of this app's.
pub(crate) fn as_the_python_app_left_it(connection: &Connection, revision: &str) {
    connection
        .execute_batch(
            "DROP TABLE schema_version; CREATE TABLE alembic_version (\n\tversion_num VARCHAR(32) NOT NULL, \n\t\
             CONSTRAINT alembic_version_pkc PRIMARY KEY (version_num)\n);",
        )
        .unwrap_or_else(|error| panic!("{error}"));
    connection
        .execute(
            "INSERT INTO alembic_version (version_num) VALUES (?1)",
            [revision],
        )
        .unwrap_or_else(|error| panic!("{error}"));
}

/// The rows in each of `tables`.
pub(crate) fn counts<'a>(
    connection: &Connection,
    tables: impl Iterator<Item = &'a String>,
) -> BTreeMap<String, i64> {
    tables
        .map(|table| {
            (
                table.clone(),
                count(connection, &format!("SELECT count(*) FROM \"{table}\"")),
            )
        })
        .collect()
}

/// One row in every table, parents first, each reference pointing at its parent's row; returns the counts.
pub(crate) fn one_row_everywhere(connection: &Connection) -> BTreeMap<String, i64> {
    let all: Vec<String> = tables(connection)
        .into_iter()
        .filter(|t| t != "schema_version" && t != "alembic_version")
        .collect();
    let mut stored: BTreeMap<String, BTreeMap<String, Value>> = BTreeMap::new();
    while stored.len() < all.len() {
        for table in &all {
            let references = references(connection, table);
            let ready = references
                .iter()
                .all(|(parent, _, _)| parent == table || stored.contains_key(parent));
            if stored.contains_key(table) || !ready {
                continue;
            }
            let mut row: BTreeMap<String, Value> = BTreeMap::new();
            for (parent, from, to) in references.iter().filter(|(parent, _, _)| parent != table) {
                row.insert(from.clone(), stored[parent][to].clone());
            }
            fill(connection, table, &mut row);
            insert(connection, table, &mut row);
            stored.insert(table.clone(), row);
        }
    }
    counts(connection, all.iter())
}

/// Inserts `row` into `table`, then notes the ID SQLite gave it.
fn insert(connection: &Connection, table: &str, row: &mut BTreeMap<String, Value>) {
    let names: Vec<String> = row.keys().map(|n| format!("\"{n}\"")).collect();
    let marks: Vec<String> = (1..=row.len()).map(|i| format!("?{i}")).collect();
    let sql = format!(
        "INSERT INTO \"{table}\" ({}) VALUES ({})",
        names.join(", "),
        marks.join(", ")
    );
    connection
        .execute(&sql, rusqlite::params_from_iter(row.values()))
        .unwrap_or_else(|error| panic!("{sql}: {error}"));
    row.insert(
        "id".to_owned(),
        Value::Integer(connection.last_insert_rowid()),
    );
}

/// A table's references: (referred table, column, referred column).
fn references(connection: &Connection, table: &str) -> Vec<(String, String, String)> {
    let mut statement = connection
        .prepare("SELECT \"table\", \"from\", \"to\" FROM pragma_foreign_key_list(?1)")
        .unwrap_or_else(|error| panic!("{error}"));
    let rows = statement
        .query_map([table], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap_or_else(|error| panic!("{error}"));
    rows.collect::<rusqlite::Result<_>>()
        .unwrap_or_else(|error| panic!("{error}"))
}

/// Fills every required column `row` lacks (not the table's own integer ID, which SQLite numbers).
fn fill(connection: &Connection, table: &str, row: &mut BTreeMap<String, Value>) {
    let mut statement = connection
        .prepare(
            "SELECT name, type, \"notnull\", dflt_value IS NOT NULL, pk FROM pragma_table_info(?1)",
        )
        .unwrap_or_else(|error| panic!("{error}"));
    let columns: Vec<(String, String, bool, bool, i64)> = statement
        .query_map([table], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })
        .unwrap_or_else(|error| panic!("{error}"))
        .collect::<rusqlite::Result<_>>()
        .unwrap_or_else(|error| panic!("{error}"));
    let key_columns = columns.iter().filter(|c| c.4 > 0).count();
    for (name, kind, not_null, has_default, pk) in columns {
        let own_id = key_columns == 1 && pk == 1 && kind == "INTEGER";
        if row.contains_key(&name) || own_id || !not_null || has_default {
            continue;
        }
        row.insert(name.clone(), filler(table, &name, &kind));
    }
}

fn filler(table: &str, column: &str, kind: &str) -> Value {
    if (table, column) == ("auto_entry_rule", "scope") {
        return Value::Text("store".to_owned()); // its store is filled as a reference: the store scope
    }
    match kind.split('(').next().unwrap_or_default() {
        "INTEGER" => Value::Integer(1),
        "BOOLEAN" => Value::Integer(0),
        "FLOAT" => Value::Real(0.5),
        "DATE" => Value::Text("2026-01-01".to_owned()),
        "DATETIME" => Value::Text("2026-01-01 00:00:00.000000".to_owned()),
        _ => Value::Text("x".to_owned()),
    }
}
