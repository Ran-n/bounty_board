/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:05.065473
+ Revised: 	2026/12/15 13:51:29.924187
*/

//! Ported from `tests/adapters/test_settings_json_robustness.py`: a busy file, repeated bad files, failing
//! listeners.

use super::disk::{ScriptedDisk, open_on};
use super::json_file::{WAIT, change, read, scratch, write};
use crate::json_file::JsonSettingsRepository;
use crate::preferences::Settings;
use crate::repository::{LoadProblem, SettingsLocked, SettingsRepository};
use bounty_board_core::log_capture::logs_at;
use bounty_board_i18n::t;
use std::{
    fs,
    sync::{Arc, Mutex, PoisonError},
};

/// Any error on read, a sharing violation included, sent a good file to .json.bad and reset the settings; then a
/// file still locked after the retries stopped the app from starting at all, with no message.
#[test]
fn regression_a_busy_settings_file_is_not_moved_aside_and_the_app_still_starts() {
    let (folder, path) = scratch();
    write(&path, r#"{"theme": "nord"}"#);
    let (repo, logged) = logs_at(tracing::Level::WARN, || {
        open_on(&path, ScriptedDisk::busy_for(u32::MAX))
    });
    assert!(*repo.current() == Settings::default() && repo.load_error() == t("settings.locked"));
    assert_eq!(read(&path), r#"{"theme": "nord"}"#);
    assert!(!folder.path().join("settings.json.bad").exists());
    assert!(
        logged
            .lines()
            .any(|line| line.contains("ERROR") && line.contains("is locked")),
        "{logged}"
    );
}

#[test]
fn test_settings_loaded_while_the_file_was_locked_are_never_saved_over_it() {
    let (_folder, path) = scratch();
    write(&path, r#"{"theme": "nord"}"#);
    let repo = open_on(&path, ScriptedDisk::busy_for(u32::MAX));
    let heard: Arc<Mutex<Vec<Settings>>> = Arc::default();
    let ears = Arc::clone(&heard);
    repo.subscribe(Box::new(move |s| {
        ears.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(s.clone())
    }));
    let refused = repo.update(&mut |s| s.theme = "dracula".to_owned());
    assert_eq!(refused, Err(SettingsLocked));
    assert_eq!(SettingsLocked.to_string(), t("settings.locked_save"));
    assert_eq!(read(&path), r#"{"theme": "nord"}"#);
    assert!(
        heard
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    );
    assert_eq!(*repo.current(), Settings::default());
}

/// Windows refuses to read a folder with "access denied": that is a broken file, not a busy one.
#[test]
fn test_a_settings_path_that_is_a_folder_is_set_aside_as_unreadable() {
    let (folder, path) = scratch();
    fs::create_dir(&path).unwrap_or_else(|error| panic!("{error}"));
    let repo = open_on(&path, ScriptedDisk::busy_for(u32::MAX));
    assert!(folder.path().join("settings.json.bad").is_dir());
    assert!(
        repo.load_error().contains("settings.json.bad"),
        "{}",
        repo.load_error()
    );
}

#[test]
fn test_a_briefly_busy_settings_file_loads_on_a_retry() {
    let (_folder, path) = scratch();
    write(&path, r#"{"theme": "nord"}"#);
    let disk = ScriptedDisk::busy_for(2);
    assert_eq!(open_on(&path, Arc::clone(&disk)).current().theme, "nord");
    assert_eq!(
        *disk.reads.lock().unwrap_or_else(PoisonError::into_inner),
        3
    );
}

/// Every corrupt file went to the same settings.json.bad, replacing the previous backup.
#[test]
fn regression_a_later_bad_file_does_not_overwrite_an_earlier_backup() {
    let (folder, path) = scratch();
    write(&path, "{first");
    JsonSettingsRepository::open(&path);
    write(&path, "{second");
    let repo = JsonSettingsRepository::open(&path);
    assert_eq!(read(&folder.path().join("settings.json.bad")), "{first");
    let others: Vec<_> = fs::read_dir(folder.path())
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".json.bad") && name != "settings.json.bad")
        .collect();
    let [other] = others.as_slice() else {
        panic!("one more backup: {others:?}");
    };
    assert_eq!(read(&folder.path().join(other)), "{second");
    assert!(repo.load_error().contains(other.as_str()));
    // settings.<YYYYmmdd-HHMMSS-micro>.json.bad, as the Python app names it.
    let stamp = other
        .trim_start_matches("settings.")
        .trim_end_matches(".json.bad");
    assert!(
        stamp.len() == 22 && stamp.chars().filter(|c| *c == '-').count() == 2,
        "{stamp}"
    );
    assert!(matches!(
        repo.load_problem(),
        Some(LoadProblem::Reset { .. })
    ));
}

/// A listener failing made the change fail after the file was written, and skipped the listeners after it.
#[test]
fn regression_a_failing_listener_neither_fails_the_save_nor_starves_the_rest() {
    let (_folder, path) = scratch();
    let repo = JsonSettingsRepository::open(&path);
    let seen: Arc<Mutex<Vec<Settings>>> = Arc::default();
    let ears = Arc::clone(&seen);
    repo.subscribe(Box::new(|_| panic!("boom")));
    repo.subscribe(Box::new(move |s| {
        ears.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(s.clone())
    }));
    let (updated, logged) = logs_at(tracing::Level::ERROR, || {
        change(&repo, &mut |s| s.theme = "nord".to_owned())
    });
    assert_eq!(updated.theme, "nord");
    assert_eq!(
        *seen.lock().unwrap_or_else(PoisonError::into_inner),
        [(*updated).clone()]
    );
    assert!(repo.flush(WAIT));
    repo.close();
    assert_eq!(JsonSettingsRepository::open(&path).current().theme, "nord");
    let lines: Vec<&str> = logged.lines().collect();
    assert!(
        lines.len() == 1 && lines[0].contains("a settings listener failed: boom"),
        "{logged}"
    );
    assert!(lines[0].contains("bounty_board::settings"), "{logged}");
    assert!(
        lines[0].contains("backtrace=Backtrace [{ fn: "),
        "the trace is logged: {logged}"
    );
}

/// A change may read the settings, and a listener may read or change them, as in the Python app (where neither
/// held a lock): nothing waits for itself.
#[test]
fn regression_a_change_or_a_listener_that_uses_the_settings_does_not_wait_for_itself() {
    let (_folder, path) = scratch();
    let repo = Arc::new(JsonSettingsRepository::open(&path));
    let weak = Arc::downgrade(&repo);
    let once = std::sync::atomic::AtomicBool::new(false);
    repo.subscribe(Box::new(move |s| {
        let Some(repo) = weak.upgrade() else { return };
        if s.theme == "nord" && !once.swap(true, std::sync::atomic::Ordering::Relaxed) {
            change(repo.as_ref(), &mut |s| s.language = "es".to_owned());
        }
    }));
    let reader = Arc::clone(&repo);
    change(repo.as_ref(), &mut |s| {
        s.theme = reader.current().theme.replace("gruvbox", "nord")
    });
    let now = repo.current();
    assert_eq!((now.theme.as_str(), now.language.as_str()), ("nord", "es"));
    assert!(repo.flush(WAIT));
    repo.close();
}
