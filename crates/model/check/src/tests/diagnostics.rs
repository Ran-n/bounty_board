/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:08.701760
+ Revised: 	2026/12/23 15:00:14.237233
*/

//! The diagnostics zip (Python's `tests/application/test_diagnostics.py`): logs, about.txt and masked settings
//! only, no rows of personal data, and one unreadable log never loses the rest.

use super::world::World;
use crate::diagnostics::{Diagnostics, DiagnosticsError, MASKED, mask, masked_settings, zip_date};
use bounty_board_core::log_capture::logs_at;
use bounty_board_settings::Settings;
use jiff::civil::{DateTime, date};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tempfile::TempDir;
use tracing::Level;

const HEADER: [&str; 2] = ["==== Bounty Board 9.9.9 started ====", "flet 0.85.3"];

/// A temporary folder with a logs folder of four files in it.
fn log_dir() -> (TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("logs");
    fs::create_dir(&folder).unwrap();
    for (name, text) in [
        ("bounty_board.log", "main line\n"),
        ("bounty_board.log.1", "older line\n"),
        ("bounty_board-errors.log", "an error\n"),
        ("sign-in-window.log", "window line\n"),
    ] {
        fs::write(folder.join(name), text).unwrap();
    }
    (tmp, folder)
}

pub fn diagnostics(w: &World, log_dir: PathBuf) -> Diagnostics<super::world::uow::CheckUow> {
    let header = Arc::new(|| HEADER.map(str::to_owned).to_vec());
    Diagnostics::new(w.settings.clone(), w.uow.clone(), log_dir, header)
}

fn personal(s: &mut Settings) {
    s.email.sender = "me@example.com".to_owned();
    s.email.recipient = "you@example.com".to_owned();
    s.telegram.chat_id = "12345".to_owned();
    s.home.label = "Rúa do Príncipe, Vigo".to_owned();
    (s.home.latitude, s.home.longitude) = (Some(42.23), Some(-8.72));
    (s.view.map.center_latitude, s.view.map.center_longitude) = (Some(42.2), Some(-8.7));
    s.stores.favourite_stores = vec![4711];
    s.view.stores.open_store = Some(4711);
    s.view.stores.open_details = vec![815];
    s.view.stores.more_details = vec![815];
    s.view.stores.history_open = vec![815];
    s.view.stores.query = "Vigo".to_owned();
    s.view.map.selected_store = Some(4711);
    s.view.map.shared_stores = vec![4711];
}

/// Every file in the zip at `path`, by name.
pub fn unzip(path: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    (0..archive.len())
        .map(|i| {
            let mut file = archive.by_index(i).unwrap();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            (file.name().unwrap().into_owned(), data)
        })
        .collect()
}

pub fn text(files: &BTreeMap<String, Vec<u8>>, name: &str) -> String {
    String::from_utf8(files[name].clone()).unwrap()
}

#[test]
fn test_zip_holds_logs_about_and_masked_settings_only() {
    let w = World::new();
    let (tmp, logs) = log_dir();
    let target = tmp.path().join("out.zip");
    let (result, log) = logs_at(Level::INFO, || diagnostics(&w, logs.clone()).build(&target));
    let result = result.unwrap();
    let files = unzip(&target);
    let names: BTreeSet<&str> = files.keys().map(String::as_str).collect();
    let expected = BTreeSet::from([
        "logs/bounty_board.log",
        "logs/bounty_board.log.1",
        "logs/bounty_board-errors.log",
        "logs/sign-in-window.log",
        "about.txt",
        "settings.json",
    ]);
    assert_eq!(names, expected);
    assert!(result.files == 6 && result.skipped.is_empty());
    assert_eq!(result.size, fs::metadata(&target).unwrap().len());
    assert_eq!(
        files["logs/bounty_board.log"],
        fs::read(logs.join("bounty_board.log")).unwrap()
    ); // as it is
    let saved = format!("diagnostics saved to {} (6 files,", target.display());
    assert!(log.contains(&saved), "{log}");
}

#[test]
fn test_personal_settings_are_masked() {
    let mut filled = Settings::default();
    personal(&mut filled);
    for path in MASKED {
        for (settings, expected) in [(&filled, "<set>"), (&Settings::default(), "<empty>")] {
            let data = masked_settings(settings).unwrap();
            let value = path.split('.').fold(&data, |at, part| &at[part]);
            assert_eq!(value, &Value::from(expected), "{path}");
        }
    }
}

#[test]
fn unit_a_setting_to_mask_that_is_gone_is_an_error_not_a_leak() {
    let mut data = bounty_board_settings::format::to_value(&Settings::default());
    let telegram = data["telegram"].as_object_mut().unwrap();
    let value = telegram.remove("chat_id").unwrap();
    telegram.insert("chat".to_owned(), value);
    let refused = mask(&mut data).unwrap_err();
    assert!(matches!(
        refused,
        DiagnosticsError::NotMasked("telegram.chat_id")
    ));
    assert!(
        refused
            .to_string()
            .contains("no setting telegram.chat_id to mask")
    );
}

/// The time now, as the user's clock shows it.
fn wall_clock() -> DateTime {
    TimeZone::system().to_datetime(Timestamp::now())
}

#[test]
fn unit_the_zips_files_carry_the_time_it_was_made() {
    let w = World::new();
    let (tmp, logs) = log_dir();
    let target = tmp.path().join("out.zip");
    let before = wall_clock().saturating_sub(2.seconds()); // a zip keeps every other second
    diagnostics(&w, logs).build(&target).unwrap();
    let after = wall_clock();
    let mut archive = zip::ZipArchive::new(fs::File::open(&target).unwrap()).unwrap();
    for i in 0..archive.len() {
        let file = archive.by_index(i).unwrap();
        let at = file.last_modified().expect("a date");
        let part = |n: u8| i8::try_from(n).unwrap();
        let day = date(
            i16::try_from(at.year()).unwrap(),
            part(at.month()),
            part(at.day()),
        );
        let at = day.at(part(at.hour()), part(at.minute()), part(at.second()), 0);
        assert!(before <= at && at <= after, "{before} {at} {after}");
    }
}

#[test]
fn unit_a_date_a_zip_cannot_hold_is_refused() {
    let held = zip_date(date(2026, 12, 19).at(23, 5, 8, 0)).unwrap();
    assert_eq!(held.to_string(), "2026-12-19 23:05:08");
    for year in [-1, 1979, 2108] {
        assert!(zip_date(date(year, 1, 1).at(0, 0, 0, 0)).is_err(), "{year}");
    }
}

#[test]
fn unit_the_logs_are_in_the_zip_in_windows_order_then_about_and_the_settings() {
    let w = World::new();
    let (tmp, logs) = log_dir();
    fs::write(logs.join("Crash.log"), "x").unwrap();
    fs::write(logs.join("a.log"), "x").unwrap();
    let target = tmp.path().join("out.zip");
    diagnostics(&w, logs).build(&target).unwrap();
    let mut archive = zip::ZipArchive::new(fs::File::open(&target).unwrap()).unwrap();
    let names: Vec<String> = (0..archive.len())
        .map(|i| archive.by_index(i).unwrap().name().unwrap().into_owned())
        .collect();
    let expected = [
        "logs/a.log",
        "logs/bounty_board-errors.log",
        "logs/bounty_board.log",
        "logs/bounty_board.log.1",
        "logs/Crash.log",
        "logs/sign-in-window.log",
        "about.txt",
        "settings.json",
    ];
    assert_eq!(names, expected);
}

#[test]
fn test_masked_settings_in_the_zip() {
    let w = World::new();
    w.update(personal);
    let (tmp, logs) = log_dir();
    let target = tmp.path().join("out.zip");
    diagnostics(&w, logs).build(&target).unwrap();
    let raw = text(&unzip(&target), "settings.json");
    let saved: Value = serde_json::from_str(&raw).unwrap();
    assert!(saved["email"]["sender"] == "<set>" && saved["home"]["latitude"] == "<set>");
    assert_eq!(saved["email"]["smtp_host"], "smtp.gmail.com"); // the shape and the rest stay
    assert!(!raw.contains("me@example.com") && !raw.contains("Vigo") && !raw.contains("42.23"));
}

#[test]
fn test_database_is_not_included() {
    let w = World::new();
    let (tmp, logs) = log_dir();
    fs::write(tmp.path().join("bounty_board.db"), b"SQLite format 3").unwrap();
    let target = tmp.path().join("out.zip");
    diagnostics(&w, logs).build(&target).unwrap();
    assert!(!unzip(&target).keys().any(|name| name.ends_with(".db")));
}

#[test]
fn test_about_has_counts_and_no_rows() {
    let w = World::new();
    let ana = w.players.add().unwrap().id.expect("saved");
    w.players.set_field(ana, "first_name", "Anaïs").unwrap();
    w.players
        .set_field(ana, "email", "anais@example.com")
        .unwrap();
    let (tmp, logs) = log_dir();
    let target = tmp.path().join("out.zip");
    diagnostics(&w, logs).build(&target).unwrap();
    let files = unzip(&target);
    let about = text(&files, "about.txt");
    assert!(
        about.starts_with(HEADER[0])
            && about.contains("players 1")
            && about.contains("unread alerts 0")
    );
    assert!(
        about.contains("theme gruvbox") && about.contains("debug_log False"),
        "{about}"
    );
    let every_file = String::from_utf8(files.into_values().flatten().collect()).unwrap();
    assert!(!every_file.contains("Anaïs") && !every_file.contains("anais@example.com"));
}

/// Holds `path` open so that nobody else can read it, as a log another program has locked.
#[cfg(windows)]
fn lock(path: &Path) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .unwrap()
}

/// Takes every permission away from `path`, as a log another program has locked.
#[cfg(unix)]
fn lock(path: &Path) -> fs::Permissions {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
    fs::metadata(path).unwrap().permissions()
}

#[test]
fn test_an_unreadable_log_is_skipped_and_noted() {
    let w = World::new();
    let (tmp, logs) = log_dir();
    let locked = logs.join("bounty_board.log.1");
    let _held = lock(&locked);
    let reason = fs::read(&locked).expect_err("it is locked").to_string();
    let target = tmp.path().join("out.zip");
    let (result, log) = logs_at(Level::WARN, || diagnostics(&w, logs.clone()).build(&target));
    let result = result.unwrap();
    let files = unzip(&target);
    assert!(
        result.skipped == ["bounty_board.log.1"] && files.contains_key("logs/bounty_board.log")
    );
    let about = text(&files, "about.txt");
    assert!(
        about.contains(&format!(
            "bounty_board.log.1: could not be read ({reason})\n"
        )),
        "{about}"
    );
    assert!(
        log.contains(&format!("could not be read ({reason})")),
        "{log}"
    );
}

#[test]
fn test_unwritable_target_raises_oserror() {
    let w = World::new();
    let (tmp, logs) = log_dir();
    let built = diagnostics(&w, logs).build(&tmp.path().join("no such folder").join("out.zip"));
    assert!(matches!(built, Err(DiagnosticsError::Io(_))));
}

#[test]
fn test_missing_logs_folder_still_builds() {
    let w = World::new();
    let tmp = tempfile::tempdir().unwrap();
    let target = tmp.path().join("out.zip");
    diagnostics(&w, tmp.path().join("nowhere"))
        .build(&target)
        .unwrap();
    let names: BTreeSet<String> = unzip(&target).into_keys().collect();
    assert_eq!(
        names,
        BTreeSet::from(["about.txt".to_owned(), "settings.json".to_owned()])
    );
}

#[test]
fn unit_the_settings_in_the_zip_keep_their_files_order() {
    let keys = |json: &str| -> Vec<String> {
        let keyed = json.lines().filter_map(|line| line.split_once("\": "));
        keyed.map(|(key, _)| key.to_owned()).collect()
    };
    let w = World::new();
    w.update(personal);
    let (tmp, logs) = log_dir();
    let target = tmp.path().join("out.zip");
    diagnostics(&w, logs).build(&target).unwrap();
    let saved = keys(&bounty_board_settings::format::to_text(&w.current()));
    assert!(saved.len() > 30, "{saved:?}");
    assert_eq!(keys(&text(&unzip(&target), "settings.json")), saved);
}
