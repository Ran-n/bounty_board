/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:16.769695
+ Revised: 	2026/12/20 01:59:01.767915
*/

//! The schema and its migrations as a whole: a new database, a migrated one opened again, one behind, one a newer
//! version upgraded, and a migration's checked transaction (Python's `test_migrations.py`).

pub(crate) mod rows;

use super::{Scratch, file_in, scratch_folder};
use crate::database::connect;
use crate::errors::OpenError;
use crate::migrate::{MIGRATIONS, Migration, in_migration, migrate};
use crate::{Database, SCHEMA_VERSION};
use bounty_board_core::log_capture::logs_at;
use rows::{count, put_venue, tables, version};
use std::collections::BTreeSet;
use tracing::Level;

const ORPHAN: &str = "INSERT INTO delivery (notification_id, channel, ok, error, attempted_at) \
     VALUES (999, 'email', 1, '', '2026-01-01 00:00:00')";

/// A second version of the schema, for the tests of a database behind.
const SECOND: Migration = Migration {
    version: 2,
    sql: "CREATE INDEX ix_scratch ON delivery (channel);",
};

#[test]
fn test_schema_has_every_table() {
    let scratch = Scratch::new();
    let expected: BTreeSet<&str> = [
        "event_page",
        "event_page_change",
        "regional",
        "regional_change",
        "notification",
        "delivery",
        "check_run",
        "venue_location",
        "prize_tier",
        "prize_item",
        "ticket_price",
        "prize_picture",
        "prize_picture_image",
        "player",
        "store",
        "store_event",
        "store_event_change",
        "attendance",
        "product",
        "product_tag",
        "product_change",
        "schema_version",
    ]
    .into_iter()
    .collect();
    let found = tables(&scratch.raw());
    assert!(found.iter().all(|t| t != "alembic_version"));
    assert!(expected.iter().all(|t| found.contains(*t)), "{found:?}");
}

#[test]
fn test_every_revision_one_at_a_time_keeps_the_data() {
    let folder = scratch_folder();
    let path = file_in(&folder, "m.db");
    let mut connection = connect(&path).unwrap_or_else(|error| panic!("{error}"));
    let steps: Vec<Migration> = MIGRATIONS.iter().copied().chain([SECOND]).collect();
    migrate(&mut connection, &path, &steps[..1]).unwrap_or_else(|error| panic!("{error}"));
    put_venue(&connection);
    for upto in 2..=steps.len() {
        migrate(&mut connection, &path, &steps[..upto]).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(version(&connection), steps[upto - 1].version);
        assert_eq!(count(&connection, "SELECT count(*) FROM venue_location"), 1);
    }
}

#[test]
fn regression_upgrading_from_any_revision_keeps_every_row() {
    // From the Python app's last revision (the hand-over) and from every version of this app's but the newest.
    let starts: Vec<Option<i64>> = std::iter::once(None)
        .chain(
            MIGRATIONS
                .iter()
                .map(|m| Some(m.version))
                .filter(|v| *v < Some(SCHEMA_VERSION)),
        )
        .collect();
    for start in starts {
        let folder = scratch_folder();
        let path = file_in(&folder, "m.db");
        let mut connection = connect(&path).unwrap_or_else(|error| panic!("{error}"));
        migrate(&mut connection, &path, &MIGRATIONS[..1]).unwrap_or_else(|error| panic!("{error}"));
        let before = rows::one_row_everywhere(&connection);
        if start.is_none() {
            rows::as_the_python_app_left_it(&connection, crate::HANDOVER_REVISION);
        }
        migrate(&mut connection, &path, MIGRATIONS)
            .unwrap_or_else(|error| panic!("{start:?}: {error}"));
        assert_eq!(
            rows::counts(&connection, before.keys()),
            before,
            "{start:?}"
        );
    }
}

#[test]
fn test_a_migration_leaving_broken_references_is_rolled_back() {
    let scratch = Scratch::new();
    let mut connection = scratch.raw();
    let (outcome, logged) = logs_at(Level::ERROR, || {
        in_migration(&mut connection, &|work| work.execute_batch(ORPHAN))
    });
    match outcome {
        Err(OpenError::BrokenReferences { tables }) => assert_eq!(tables, vec!["delivery"]),
        other => panic!("expected broken references, got {other:?}"),
    }
    assert!(
        logged.contains("broken reference(s) in ['delivery']"),
        "{logged}"
    );
    assert_eq!(count(&connection, "SELECT count(*) FROM delivery"), 0);
    let error = OpenError::BrokenReferences {
        tables: vec!["delivery".to_owned(), "notification".to_owned()],
    };
    assert_eq!(
        error.to_string(),
        "broken references in delivery, notification"
    );
}

#[test]
fn test_foreign_keys_are_back_on_after_a_migration() {
    let scratch = Scratch::new();
    let on = |connection: &rusqlite::Connection| count(connection, "PRAGMA foreign_keys");
    assert_eq!(on(scratch.work().reading()), 1);
    let mut connection = scratch.raw();
    let failed = in_migration(&mut connection, &|work| work.execute_batch("NOT SQL"));
    assert!(matches!(failed, Err(OpenError::Sqlite(_))));
    assert_eq!(on(&connection), 1);
}

/// Makes `connection` refuse to turn foreign keys on.
fn keep_foreign_keys_off(connection: &mut rusqlite::Connection) {
    use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
    let hook = |asked: AuthContext<'_>| match asked.action {
        AuthAction::Pragma {
            pragma_name: "foreign_keys",
            pragma_value: Some("ON"),
        } => Authorization::Deny,
        _ => Authorization::Allow,
    };
    connection
        .authorizer(Some(hook))
        .unwrap_or_else(|error| panic!("{error}"));
}

#[test]
fn regression_foreign_keys_left_off_are_never_silent() {
    let scratch = Scratch::new();
    let mut connection = scratch.raw();
    keep_foreign_keys_off(&mut connection);
    let (both, logged) = logs_at(Level::ERROR, || {
        in_migration(&mut connection, &|work| work.execute_batch(ORPHAN))
    });
    assert!(
        matches!(both, Err(OpenError::BrokenReferences { .. })),
        "{both:?}"
    );
    assert!(
        logged.contains(
            "foreign keys could not be turned back on after a failed migration: not authorized"
        ),
        "{logged}"
    );
    let (alone, logged) = logs_at(Level::ERROR, || in_migration(&mut connection, &|_| Ok(())));
    let error = alone.expect_err("the failure is the migration's own");
    assert!(error.to_string().contains("not authorized"), "{error}");
    assert!(!logged.contains("foreign keys"), "{logged}");
}

#[test]
fn test_migrating_a_migrated_database_changes_nothing() {
    let scratch = Scratch::new();
    put_venue(&scratch.raw());
    let again = Database::open(scratch.db.path()).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(scratch.count("SELECT count(*) FROM venue_location"), 1);
    assert_eq!(version(&scratch.raw()), SCHEMA_VERSION);
    drop(again);
}

#[test]
fn regression_an_up_to_date_database_is_left_without_loading_alembic() {
    let scratch = Scratch::new();
    let sql_before = rows::schema(&scratch.raw());
    let (opened, logged) = logs_at(Level::INFO, || Database::open(scratch.db.path()));
    assert!(opened.is_ok());
    assert!(
        logged.contains("database schema up to date") && !logged.contains("upgraded"),
        "{logged}"
    );
    assert_eq!(rows::schema(&scratch.raw()), sql_before);
}

#[test]
fn test_a_database_behind_is_upgraded() {
    let folder = scratch_folder();
    let path = file_in(&folder, "m.db");
    let mut connection = connect(&path).unwrap_or_else(|error| panic!("{error}"));
    migrate(&mut connection, &path, MIGRATIONS).unwrap_or_else(|error| panic!("{error}"));
    let steps: Vec<Migration> = MIGRATIONS.iter().copied().chain([SECOND]).collect();
    let (outcome, logged) = logs_at(Level::INFO, || migrate(&mut connection, &path, &steps));
    assert!(outcome.is_ok());
    assert!(
        version(&connection) == 2 && logged.contains("database schema upgraded"),
        "{logged}"
    );
    assert!(
        rows::schema(&connection)
            .iter()
            .any(|row| row.1 == "ix_scratch")
    );
}

#[test]
fn test_the_notification_log_is_indexed_by_page() {
    let scratch = Scratch::new();
    let indexed: Vec<String> = rows::strings(
        &scratch.raw(),
        "SELECT ii.name FROM pragma_index_list('notification') AS il, pragma_index_info(il.name) AS ii \
         WHERE (SELECT count(*) FROM pragma_index_info(il.name)) = 1",
    );
    assert!(
        indexed.iter().any(|column| column == "page_url"),
        "{indexed:?}"
    );
}

#[test]
fn regression_a_failed_migrations_table_changes_are_rolled_back_too() {
    let scratch = Scratch::new();
    let mut connection = scratch.raw();
    let outcome = in_migration(&mut connection, &|work| {
        work.execute_batch("CREATE TABLE scratch (id INTEGER PRIMARY KEY)")?;
        work.execute_batch(ORPHAN)
    });
    assert!(matches!(outcome, Err(OpenError::BrokenReferences { .. })));
    assert!(!tables(&connection).contains("scratch"));
}

#[test]
fn regression_a_table_named_with_an_apostrophe_is_quoted_as_python_quotes_it() {
    let scratch = Scratch::new();
    let mut connection = scratch.raw();
    let (outcome, logged) = logs_at(Level::ERROR, || {
        in_migration(&mut connection, &|work| {
            work.execute_batch(
                r#"CREATE TABLE "it's" (id INTEGER PRIMARY KEY, up INTEGER REFERENCES "it's" (id));
                   INSERT INTO "it's" VALUES (1, 99);"#,
            )
        })
    });
    assert!(matches!(outcome, Err(OpenError::BrokenReferences { .. })));
    assert!(
        logged.contains(r#"1 broken reference(s) in ["it's"]"#),
        "{logged}"
    );
}

#[test]
fn test_references_broken_before_a_migration_are_logged_not_fatal() {
    let scratch = Scratch::new();
    let mut connection = scratch.raw();
    connection
        .execute_batch(&format!(
            "PRAGMA foreign_keys=OFF; {ORPHAN}; PRAGMA foreign_keys=ON;"
        ))
        .unwrap_or_else(|error| panic!("{error}"));
    let (outcome, logged) = logs_at(Level::WARN, || {
        in_migration(&mut connection, &|work| {
            work.execute_batch("CREATE INDEX ix_scratch ON delivery (channel)")
        })
    });
    assert!(outcome.is_ok());
    assert!(
        logged.contains("database already had 1 broken reference(s) in ['delivery']"),
        "{logged}"
    );
    assert!(
        rows::schema(&connection)
            .iter()
            .any(|row| row.1 == "ix_scratch")
    );
}

#[test]
fn regression_a_database_a_newer_version_upgraded_is_refused_untouched() {
    let scratch = Scratch::new();
    scratch
        .raw()
        .execute_batch("UPDATE schema_version SET version = 9999")
        .unwrap_or_else(|error| panic!("{error}"));
    let before = rows::schema(&scratch.raw());
    let (refused, logged) = logs_at(Level::ERROR, || Database::open(scratch.db.path()));
    match refused {
        Err(error @ OpenError::TooNew { version: 9999 }) => {
            assert_eq!(
                error.to_string(),
                "the database is at schema version 9999, newer than this app knows"
            );
            assert_eq!(
                error.user_message(),
                Some(bounty_board_i18n::t("startup.database_newer"))
            );
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
    assert!(logged.contains("schema version 9999 unknown"), "{logged}");
    assert_eq!(version(&scratch.raw()), 9999);
    assert_eq!(rows::schema(&scratch.raw()), before);
}

#[test]
fn unit_a_file_with_tables_but_no_version_is_refused_untouched() {
    let folder = scratch_folder();
    let path = file_in(&folder, "other.db");
    let other = connect(&path).unwrap_or_else(|error| panic!("{error}"));
    other
        .execute_batch("CREATE TABLE notes (id INTEGER PRIMARY KEY)")
        .unwrap_or_else(|error| panic!("{error}"));
    let refused = Database::open(&path).expect_err("not this app's database");
    assert!(matches!(refused, OpenError::Unrecognised) && refused.user_message().is_none());
    assert_eq!(tables(&other), BTreeSet::from(["notes".to_owned()]));
    other
        .execute_batch("CREATE TABLE schema_version (id INTEGER, version INTEGER)")
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(matches!(
        Database::open(&path),
        Err(OpenError::Unrecognised)
    ));
}

#[test]
fn unit_a_database_that_cannot_be_opened_says_why() {
    let folder = scratch_folder();
    let refused = Database::open(folder.path()).expect_err("a folder is no database");
    assert!(
        matches!(refused, OpenError::Sqlite(_))
            && refused.to_string().starts_with("the database failed: ")
    );
}
