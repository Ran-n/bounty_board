/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:04.930144
+ Revised: 	2026/12/15 13:51:29.895123
*/

//! Ported from `tests/adapters/test_settings_json.py`.

use super::disk::{ScriptedDisk, open_on};
use crate::disk::StdDisk;
use crate::json_file::JsonSettingsRepository;
use crate::preferences::Settings;
use crate::repository::{LoadProblem, SettingsRepository};
use crate::settings_file::{REPLACE_ATTEMPTS, SettingsFile};
use crate::view_state::WindowSize;
use crate::writer::SaveError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_i18n::t;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use tempfile::TempDir;

pub const WAIT: Duration = Duration::from_secs(5);

/// A scratch folder and the settings file's path in it.
pub fn scratch() -> (TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap_or_else(|error| panic!("{error}"));
    let path = folder.path().join("settings.json");
    (folder, path)
}

pub fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

pub fn write(path: &Path, text: &str) {
    fs::write(path, text).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
}

pub fn change(
    repo: &dyn SettingsRepository,
    change: &mut dyn FnMut(&mut Settings),
) -> Arc<Settings> {
    repo.update(change)
        .unwrap_or_else(|error| panic!("{error}"))
}

/// Changes the settings and waits until the writer has put them in the file.
fn save(path: &Path, edit: &mut dyn FnMut(&mut Settings)) {
    let repo = JsonSettingsRepository::open(path);
    change(&repo, edit);
    assert!(repo.flush(WAIT));
    repo.close();
}

#[test]
fn test_defaults_when_file_missing() {
    let (_folder, path) = scratch();
    let repo = JsonSettingsRepository::open(&path);
    assert!(repo.current().regions == ["Europe"] && repo.load_error().is_empty());
}

#[test]
fn test_update_persists_and_notifies() {
    let (folder, path) = scratch();
    let repo = JsonSettingsRepository::open(&path);
    let seen: Arc<Mutex<Vec<Settings>>> = Arc::default();
    let heard = Arc::clone(&seen);
    repo.subscribe(Box::new(move |s| {
        heard
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(s.clone())
    }));
    change(&repo, &mut |s| {
        s.regions = vec!["Oceania".to_owned()];
        s.email.sender = "me@x.test".to_owned();
    });
    assert!(repo.flush(WAIT));
    let saved: serde_json::Value = serde_json::from_str(&read(&path)).unwrap_or_default();
    assert_eq!(saved["email"]["sender"], "me@x.test");
    assert_eq!(
        JsonSettingsRepository::open(&path).current().regions,
        ["Oceania"]
    );
    assert_eq!(
        seen.lock().unwrap_or_else(PoisonError::into_inner)[0].regions,
        ["Oceania"]
    );
    assert!(!folder.path().join("settings.json.tmp").exists());
}

#[test]
fn test_update_works_on_a_copy() {
    let (_folder, path) = scratch();
    let repo = JsonSettingsRepository::open(&path);
    let before = repo.current();
    change(&repo, &mut |s| s.regions.push("Oceania".to_owned()));
    assert_eq!(before.regions, ["Europe"]);
}

#[test]
fn test_corrupt_file_is_moved_aside_and_reported() {
    let (folder, path) = scratch();
    write(&path, "{not json");
    let repo = JsonSettingsRepository::open(&path);
    assert_eq!(repo.current().regions, ["Europe"]);
    assert!(repo.load_error().contains("reset"), "{}", repo.load_error());
    assert_eq!(read(&folder.path().join("settings.json.bad")), "{not json");
}

/// The move to .json.bad was unguarded: an error there (file locked) killed startup.
#[test]
fn regression_a_corrupt_file_that_cannot_be_moved_still_starts_on_defaults() {
    let (_folder, path) = scratch();
    write(&path, "{not json");
    let (repo, logged) = logs_at(tracing::Level::ERROR, || {
        open_on(&path, ScriptedDisk::locked_for(u32::MAX))
    });
    assert_eq!(repo.current().regions, ["Europe"]);
    assert!(
        logged.contains("could not be moved") && logged.contains("Access is denied"),
        "{logged}"
    );
    assert_eq!(read(&path), "{not json");
    // Told, as the next save replaces the file.
    assert_eq!(repo.load_error(), t("settings.reset_unmoved"));
    assert_eq!(repo.load_problem(), Some(LoadProblem::Unmoved));
}

#[test]
fn test_wrong_shape_is_reported() {
    let (_folder, path) = scratch();
    write(&path, r#"{"email": "nope"}"#);
    assert!(!JsonSettingsRepository::open(&path).load_error().is_empty());
}

#[test]
fn test_file_with_utf8_bom_loads() {
    let (_folder, path) = scratch();
    fs::write(&path, b"\xef\xbb\xbf{\"theme\": \"nord\"}")
        .unwrap_or_else(|error| panic!("{error}"));
    let repo = JsonSettingsRepository::open(&path);
    assert!(repo.current().theme == "nord" && repo.load_error().is_empty());
}

#[test]
fn test_view_state_survives_a_restart() {
    let (_folder, path) = scratch();
    save(&path, &mut |s| {
        s.view.tab = "map".to_owned();
        s.view.regionals.query = "utrecht".to_owned();
        s.view.window.width = 1400.0.into();
    });
    let reloaded = JsonSettingsRepository::open(&path).current().view.clone();
    assert_eq!(
        (reloaded.tab.as_str(), reloaded.regionals.query.as_str()),
        ("map", "utrecht")
    );
    assert_eq!(reloaded.window.width, WindowSize::from(1400.0));
}

#[test]
fn test_the_chosen_browser_round_trips() {
    let (_folder, path) = scratch();
    save(&path, &mut |s| s.browser = "FIREFOX.EXE".to_owned());
    assert_eq!(
        JsonSettingsRepository::open(&path).current().browser,
        "FIREFOX.EXE"
    );
}

#[test]
fn test_an_older_settings_file_without_a_browser_uses_the_default() {
    let (_folder, path) = scratch();
    write(&path, r#"{"theme": "gruvbox"}"#);
    let repo = JsonSettingsRepository::open(&path);
    assert!(repo.current().browser.is_empty() && repo.load_error().is_empty());
}

#[test]
fn test_an_older_settings_file_without_the_registered_filter_shows_every_event() {
    let (_folder, path) = scratch();
    write(&path, r#"{"view": {"stores": {"query": "vigo"}}}"#);
    let stores = JsonSettingsRepository::open(&path)
        .current()
        .view
        .stores
        .clone();
    assert_eq!(
        (stores.query.as_str(), stores.registered.as_str()),
        ("vigo", "")
    );
}

#[test]
fn test_the_registered_filter_round_trips() {
    let (_folder, path) = scratch();
    save(&path, &mut |s| s.view.stores.registered = "*".to_owned());
    assert_eq!(
        JsonSettingsRepository::open(&path)
            .current()
            .view
            .stores
            .registered,
        "*"
    );
}

#[test]
fn test_a_briefly_locked_file_is_saved_on_a_retry() {
    let (_folder, path) = scratch();
    let disk = ScriptedDisk::locked_for(2);
    let ((), logged) = logs_at(tracing::Level::WARN, || {
        let repo = open_on(&path, Arc::clone(&disk));
        change(&repo, &mut |s| s.theme = "nord".to_owned());
        assert!(repo.flush(WAIT));
        repo.close();
    });
    assert_eq!(ScriptedDisk::count(&disk.replaces), 3);
    let saved: serde_json::Value = serde_json::from_str(&read(&path)).unwrap_or_default();
    assert_eq!(saved["theme"], "nord");
    assert!(logged.contains("is in use"), "{logged}");
}

/// The change is made in memory; the write fails on the writer's thread and the listeners are told.
#[test]
fn test_a_file_locked_for_good_is_reported_to_the_failure_listeners() {
    let (_folder, path) = scratch();
    let disk = ScriptedDisk::locked_for(99);
    let repo = open_on(&path, Arc::clone(&disk));
    let failures: Arc<Mutex<Vec<String>>> = Arc::default();
    let told = Arc::clone(&failures);
    repo.subscribe_write_failed(Box::new(move |error| {
        let denied =
            matches!(error, SaveError::File(e) if e.kind() == std::io::ErrorKind::PermissionDenied);
        told.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(format!("{denied}"));
    }));
    let ((), logged) = logs_at(tracing::Level::ERROR, || {
        assert_eq!(
            change(&repo, &mut |s| s.theme = "nord".to_owned()).theme,
            "nord"
        );
        assert!(repo.flush(WAIT));
    });
    let attempts = usize::try_from(REPLACE_ATTEMPTS).unwrap_or_default();
    assert!(
        ScriptedDisk::count(&disk.replaces) == attempts && logged.contains("stayed locked"),
        "{logged}"
    );
    assert_eq!(
        *failures.lock().unwrap_or_else(PoisonError::into_inner),
        ["true"]
    );
    repo.close();
}

/// For each sync of the real disk: the file synced, and whether the file it replaces already held settings then.
static SYNCED: Mutex<Vec<(PathBuf, bool)>> = Mutex::new(Vec::new());

/// The real sync (`File::sync_all`), noting when it happens (what the Python test did by patching `os.fsync`).
fn watched_sync(file: &fs::File, path: &Path) -> io::Result<()> {
    let target = path.with_extension(""); // settings.json.tmp → settings.json
    let early =
        target.exists() && fs::read_to_string(&target).is_ok_and(|text| text.contains("regions"));
    SYNCED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push((path.to_owned(), early));
    file.sync_all()
}

/// Without the flush a power cut after the swap could leave an empty settings file.
#[test]
fn test_settings_are_on_disk_before_they_replace_the_old_file() {
    let (_folder, path) = scratch();
    let repo = JsonSettingsRepository::open_on(SettingsFile {
        path: path.clone(),
        disk: Arc::new(StdDisk::synced_by(watched_sync)),
        pause: Duration::ZERO,
        newline: crate::format::NEWLINE,
    });
    change(&repo, &mut |s| s.regions = vec!["Oceania".to_owned()]);
    assert!(repo.flush(WAIT));
    let synced: Vec<bool> = SYNCED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter(|(synced, _)| synced.parent() == path.parent())
        .map(|(_, early)| *early)
        .collect();
    assert_eq!(
        synced,
        [false],
        "flushed once, before the new file took the old one's place"
    );
    repo.close();
    assert_eq!(
        JsonSettingsRepository::open(&path).current().regions,
        ["Oceania"]
    );
}

#[test]
fn unit_a_write_that_fails_for_another_reason_is_not_tried_again_and_a_failing_listener_starves_none()
 {
    let (_folder, path) = scratch();
    let disk = ScriptedDisk::busy_for(0);
    disk.broken
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let repo = open_on(&path, Arc::clone(&disk));
    let failures: Arc<Mutex<Vec<String>>> = Arc::default();
    let told = Arc::clone(&failures);
    repo.subscribe_write_failed(Box::new(|_| panic!("listener bug")));
    repo.subscribe_write_failed(Box::new(move |error| {
        told.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(error.to_string());
    }));
    let ((), logged) = logs_at(tracing::Level::ERROR, || {
        change(&repo, &mut |s| s.theme = "nord".to_owned());
        assert!(repo.flush(WAIT));
    });
    assert_eq!(ScriptedDisk::count(&disk.replaces), 1);
    assert_eq!(
        *failures.lock().unwrap_or_else(PoisonError::into_inner),
        ["the disk is gone"]
    );
    assert!(
        logged.contains("a settings write-failure listener failed: listener bug"),
        "{logged}"
    );
    repo.close();
}
