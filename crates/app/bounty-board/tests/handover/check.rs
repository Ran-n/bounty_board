/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 21:25:04.835482
+ Revised: 	2026/12/23 04:18:07.842705
*/

//! The data folder the last 0.x left (docs/rust-rewrite.md, "Data hand-over"), and what a run of this app must have
//! made of it: the database taken over in place with every row as the Python app reads it, a whole copy of the old
//! file beside it, the pictures and the old log kept. 0.14 to 0.18 left their database at Alembic revision 0013, 0.19
//! at 0015: the folder of each is as that version left it. Shared by the app's hand-over tests and `tools/release`'s 0.19
//! tests (each includes this file; `logged.rs` adds what a run of the app's executable writes in its log).
//!
//! The folder is put together from fixtures: the database the Python migrations built at their last revision from
//! demo data (`crates/platform/database/fixtures/python_0015.db`, with what Python reads from it in that crate's
//! `goldens/python_0015.json`), and the settings file of every 0.x since 0.15, the pictures and a log, each written by
//! the Python app's own code (`tests/handover/data`, `scripts/goldens/h_fixture.py` at tag `v1.0.0`).

use rusqlite::{Connection, OpenFlags, types::Value as Sql};
use serde_json::{Map, Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Every 0.x since 0.15, whose settings file a person may still have.
pub const VERSIONS: [&str; 6] = ["0.15.0", "0.16.0", "0.16.1", "0.17.0", "0.18.0", "0.19.0"];
/// The tables the Python app's revisions after 0013 created, the last created first: none is in a 0.15 to 0.18 file.
const ADDED_AFTER_0013: [&str; 5] = [
    "auto_entry_skip",
    "auto_entry_rule_kind",
    "auto_entry_rule_day",
    "auto_entry_rule",
    "auto_entry",
];
/// The line the database writes when it takes a 0.x file over.
pub const TAKEN_OVER: &str = "taken over from the Python app at Alembic revision 0015";
/// What the data folder holds besides the database and the settings, copied whole.
const FOLDERS: [&str; 3] = ["logs", "product_pictures", "prize_pictures"];
/// The table of the arms for automatic entries, the one whose rows a person's arms live in.
pub const ARMS: &str = "auto_entry";
/// The file of the database in a data folder.
pub const DATABASE: &str = "bounty_board.db";

/// The checkout (each crate sits in `crates/<group>/<name>`).
fn checkout() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("the checkout")
        .to_path_buf()
}

/// The 0.x data folder's files other than the database.
pub fn data_fixture() -> PathBuf {
    checkout().join("crates/app/bounty-board/tests/handover/data")
}

/// The database the last 0.x left.
pub fn database_fixture() -> PathBuf {
    checkout().join("crates/platform/database/fixtures/python_0015.db")
}

/// Every file under `folder`, by its path from there, with its bytes.
fn files_in(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in
            fs::read_dir(&next).unwrap_or_else(|error| panic!("{}: {error}", next.display()))
        {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let bytes = fs::read(&path).expect("a fixture file");
                found.push((
                    path.strip_prefix(folder).expect("inside").to_path_buf(),
                    bytes,
                ));
            }
        }
    }
    found.sort();
    found
}

/// The Alembic revision 0.x `version` left its database at: 0.15 to 0.18 never had automatic entries (0014, 0015).
pub fn revision_left_by(version: &str) -> &'static str {
    if version == VERSIONS[5] {
        "0015"
    } else {
        "0013"
    }
}

/// The database at `path`, made at the last revision, as the Python app left it at 0013.
fn back_to_0013(path: &Path) {
    let connection = Connection::open(path).expect("the 0.x database");
    for table in ADDED_AFTER_0013 {
        connection
            .execute_batch(&format!("DROP TABLE {table}"))
            .expect("a later revision's table");
    }
    connection
        .execute("UPDATE alembic_version SET version_num = '0013'", [])
        .expect("its revision");
}

/// Writes into `data` the folder 0.x `version` left, as it left it: its database (at 0.19, its arms for automatic
/// entries included), settings, pictures and log.
pub fn left_by_0x(data: &Path, version: &str) {
    fs::create_dir_all(data).expect("the data folder");
    fs::copy(database_fixture(), data.join(DATABASE)).expect("the 0.x database");
    if revision_left_by(version) == "0013" {
        back_to_0013(&data.join(DATABASE));
    }
    let settings = data_fixture().join(format!("settings_{version}.json"));
    fs::copy(&settings, data.join("settings.json"))
        .unwrap_or_else(|error| panic!("{}: {error}", settings.display()));
    for folder in FOLDERS {
        for (name, bytes) in files_in(&data_fixture().join(folder)) {
            let target = data.join(folder).join(name);
            fs::create_dir_all(target.parent().expect("a folder")).expect("its folder");
            fs::write(target, bytes).expect("a 0.x file");
        }
    }
}

/// What this app must have made of a folder [`left_by_0x`] wrote in `data`, once it opened it: the database taken
/// over at this app's schema version 1, Alembic's table gone, with every row of `python`, the tables the Python app
/// reads from the 0.x file left there at the last revision ([`python_tables`] for one left as written; a file left at
/// 0013 has the later revisions' tables empty); a whole copy of that file beside it; the pictures untouched.
pub fn assert_kept(data: &Path, python: Map<String, Value>) {
    let backup = opened(&data.join("bounty_board.db.0x-backup"));
    let revision: String = backup
        .query_row("SELECT version_num FROM alembic_version", [], |row| {
            row.get(0)
        })
        .expect("the copy's revision");
    let (as_left, mut python) = at_revision(python, &revision);
    assert_holds(&backup, &as_left, "the copy of the 0.x file");
    python.remove("alembic_version");
    let taken_over = opened(&data.join(DATABASE));
    let version: i64 = taken_over
        .query_row("SELECT version FROM schema_version", [], |row| row.get(0))
        .expect("this app's schema version");
    assert_eq!(version, 1);
    assert_holds(&taken_over, &python, "the database");
    for folder in &FOLDERS[1..] {
        assert_eq!(
            files_in(&data.join(folder)),
            files_in(&data_fixture().join(folder)),
            "{folder}"
        );
    }
}

/// Every table the Python app read from the 0.x file [`left_by_0x`] writes, by name, the arms for automatic entries
/// among them.
pub fn python_tables() -> Map<String, Value> {
    let golden: Value = serde_json::from_slice(
        &fs::read(checkout().join("crates/platform/database/goldens/python_0015.json"))
            .expect("the golden"),
    )
    .expect("the golden is JSON");
    let tables = golden["tables"]
        .as_object()
        .expect("the golden's tables")
        .clone();
    assert!(
        !tables[ARMS]["rows"]
            .as_array()
            .expect("its rows")
            .is_empty(),
        "the 0.x file holds arms, so their take-over is compared"
    );
    tables
}

/// `python`, the tables at the last revision, as a file left at `revision` holds them, and as this app takes it over.
fn at_revision(
    python: Map<String, Value>,
    revision: &str,
) -> (Map<String, Value>, Map<String, Value>) {
    if revision == "0015" {
        return (python.clone(), python);
    }
    assert_eq!(revision, "0013", "only 0013 and 0015 are left by a 0.x");
    let (mut as_left, mut taken_over) = (python.clone(), python);
    for table in ADDED_AFTER_0013 {
        as_left.remove(table);
        taken_over[table]["rows"] = json!([]);
    }
    as_left["alembic_version"]["rows"] = json!([[revision]]);
    (as_left, taken_over)
}

fn opened(path: &Path) -> Connection {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// `connection` holds exactly the tables `expected` lists (besides this app's version table), row for row.
fn assert_holds(connection: &Connection, expected: &Map<String, Value>, what: &str) {
    let mut tables = table_names(connection);
    tables.retain(|table| table != "schema_version");
    let mut names: Vec<String> = expected.keys().cloned().collect();
    names.sort();
    assert_eq!(tables, names, "{what}: its tables");
    for table in &tables {
        assert_eq!(
            &rows_of(connection, table),
            &expected[table],
            "{what}: table {table}"
        );
    }
}

fn table_names(connection: &Connection) -> Vec<String> {
    let sql = "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\' ORDER BY name";
    let mut statement = connection.prepare(sql).expect("the tables");
    let names = statement
        .query_map([], |row| row.get(0))
        .expect("their names");
    names.map(|name| name.expect("a name")).collect()
}

/// Every row of `table` as SQLite returns it, with its column names, as the golden lists them.
fn rows_of(connection: &Connection, table: &str) -> Value {
    let mut statement = connection
        .prepare(&format!("SELECT * FROM \"{table}\" ORDER BY rowid"))
        .expect("a table");
    let columns: Vec<String> = statement.column_names().map(str::to_owned).collect();
    let width = columns.len();
    let rows: Vec<Value> = statement
        .query_map([], |row| {
            (0..width)
                .map(|i| row.get::<_, Sql>(i).map(cell))
                .collect::<rusqlite::Result<Vec<_>>>()
        })
        .expect("its rows")
        .map(|row| Value::Array(row.expect("a row")))
        .collect();
    json!({ "columns": columns, "rows": rows })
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
