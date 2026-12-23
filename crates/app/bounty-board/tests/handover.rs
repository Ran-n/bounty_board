/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 21:25:04.990072
+ Revised: 	2026/12/23 04:18:07.811889
*/

//! The hand-over of a person's data (docs/rust-rewrite.md, "Data hand-over"), in one process: the settings file of
//! every 0.x since 0.15 loads as the Python app reads it, and the app's real composition, opened on the data folder
//! the last 0.x left, takes its database over with every row as Python reads it, keeps its pictures and reads its
//! settings, reaching nothing outside this computer (a proxy that answers nothing, no registry, no credential store).
//! The same folder opened by a person's run of the executable is `tests/desktop/handover.rs`'s.

#![cfg(windows)]

#[path = "handover/check.rs"]
mod check;

use bounty_board::{
    composition::{self, Names, Reach},
    paths::DataFolder,
    shutdown::Shutdown,
};
use bounty_board_core::log_capture::logs_at;
use bounty_board_http::Route;
use bounty_board_releases::{GITLAB_RELEASES_ENV, RELEASES_ENV};
use bounty_board_settings::{
    JsonSettingsRepository, SettingsRepository,
    format::{to_text, to_value},
};
use bounty_board_vault::NoKeyring;
use bounty_board_windows::{Packaged, RegKey, Registry, registry::missing};
use serde_json::Value;
use std::{ffi::OsString, fs, io, path::Path, sync::Arc, time::Duration};

/// Nothing answers here: every request through it fails at once.
const DEAD: &str = "http://127.0.0.1:9";

/// What the Python app reads from each version's settings file (`scripts/goldens/h.py` at tag `v1.0.0`).
fn golden() -> Value {
    serde_json::from_str(include_str!("../goldens/handover_settings.json"))
        .expect("the golden is JSON")
}

/// JSON values equal as Python compares them: `1180 == 1180.0`.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(key, value)| y.get(key).is_some_and(|other| same(value, other)))
        }
        _ => a == b,
    }
}

/// `repo`'s settings are the ones the Python app read from `version`'s file, and are saved as it saved them.
fn assert_read_as_python(repo: &dyn SettingsRepository, version: &str) {
    let golden = &golden()[version];
    let current = repo.current();
    assert!(
        same(&to_value(&current), &golden["loaded"]),
        "{version}: {:#}",
        to_value(&current)
    );
    assert_eq!(
        to_text(&current),
        golden["written"].as_str().expect("the text"),
        "{version}"
    );
    assert_eq!(repo.load_error(), "", "{version}");
}

#[test]
fn golden_the_settings_file_of_every_0x_since_0_15_loads_as_the_python_app_reads_it() {
    for version in check::VERSIONS {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let path = folder.path().join("settings.json");
        let text = fs::read(check::data_fixture().join(format!("settings_{version}.json")))
            .expect("the file");
        fs::write(&path, &text).expect("the settings file");
        let repo = JsonSettingsRepository::open(&path);
        assert_read_as_python(&repo, version);
        assert_eq!(
            fs::read(&path).expect("still there"),
            text,
            "{version}: reading it changes nothing"
        );
    }
}

/// A registry with nothing in it, which refuses every change: nothing here may write the user's.
struct NoRegistry;

fn refused() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "no registry in the tests")
}

impl Registry for NoRegistry {
    fn read(&self, _: RegKey<'_>, _: &str) -> io::Result<String> {
        Err(missing())
    }
    fn write(&self, _: RegKey<'_>, _: &str, _: &str) -> io::Result<()> {
        Err(refused())
    }
    fn delete(&self, _: RegKey<'_>, _: &str) -> io::Result<()> {
        Err(refused())
    }
    fn subkeys(&self, _: RegKey<'_>) -> io::Result<Vec<String>> {
        Err(missing())
    }
}

/// A person's reach on this computer only.
fn nowhere() -> Reach {
    Reach {
        route: Route::Proxy(DEAD.to_owned()),
        registry: Arc::new(NoRegistry),
        keyring: Arc::new(NoKeyring),
        variables: Arc::new(|name: &str| {
            [RELEASES_ENV, GITLAB_RELEASES_ENV]
                .contains(&name)
                .then(|| OsString::from(format!("{DEAD}/latest.json")))
        }),
        packaged: Packaged::new(None, std::env::current_exe().ok()),
        licence_server: DEAD.to_owned(),
        names: Names::scratch("nowhere"),
    }
}

/// The real composition opened on `data` and shut down again; what it logged while it opened.
fn opened_and_closed(data: &Path, version: &str) -> String {
    let folder = DataFolder::at(data.to_path_buf()).expect("the data folder");
    let (services, logged) = logs_at(tracing::Level::INFO, || {
        composition::open_on(&folder, &nowhere())
    });
    let services = services.unwrap_or_else(|error| panic!("{version}: {error}; {logged}"));
    assert_read_as_python(services.settings.as_ref(), version);
    let last = services.board.last_run().expect("the board reads the runs");
    assert!(last.is_some(), "{version}: the 0.x copy's checks are there");
    let shutdown = Shutdown::new();
    composition::hold(&services, &shutdown);
    shutdown.run("the test", Duration::from_secs(10));
    assert!(shutdown.finished(), "{version}");
    drop(services);
    logged
}

#[test]
fn golden_a_0x_data_folder_is_wired_as_the_python_app_left_it() {
    for version in check::VERSIONS {
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let data = scratch.path().join("data");
        check::left_by_0x(&data, version);
        let settings = fs::read(data.join("settings.json")).expect("the settings");
        let logged = opened_and_closed(&data, version);
        assert!(logged.contains(check::TAKEN_OVER), "{version}: {logged}");
        check::assert_kept(&data, check::python_tables());
        assert_eq!(
            fs::read(data.join("settings.json")).expect("the settings"),
            settings,
            "{version}"
        );
    }
}

#[test]
fn regression_a_0_17_or_0_18_data_folder_updated_straight_to_this_app_is_taken_over_not_refused() {
    // A 0.x copy's updater sees only the newest release: 0.17 and 0.18 update themselves straight to 1.0; 0.14 to
    // 0.18 leave revision 0013, which this app refused ("update 0.x first") although no 0.x was offered any more.
    for version in &check::VERSIONS[..5] {
        assert_eq!(check::revision_left_by(version), "0013", "{version}");
    }
    let version = check::VERSIONS[4];
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let data = scratch.path().join("data");
    check::left_by_0x(&data, version);
    let logged = opened_and_closed(&data, version);
    assert!(
        logged.contains("database at Alembic revision 0013 brought to 0015")
            && logged.contains(check::TAKEN_OVER),
        "{logged}"
    );
    check::assert_kept(&data, check::python_tables());
}
