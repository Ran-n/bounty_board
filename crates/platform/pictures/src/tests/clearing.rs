/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 11:39:27.805509
+ Revised: 	2026/12/22 11:39:27.805509
*/

//! `HttpPictureFiles::remove_others`: the copies of pictures nothing shows any more are deleted, every other file in
//! the folder stays (`docs/design-decisions.md`, "Product pictures nothing shows are deleted").

use super::files::{folder, listed};
use crate::files::HttpPictureFiles;
use crate::names::file_name;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::pictures::{Clearing, PictureFiles, Removed};
use bounty_board_core::stop::StopSignal;
use bounty_board_http::testing::Reply;
use bounty_board_http::testing::Server;
use std::path::Path;
use std::time::{Duration, SystemTime};

const OLD: &str = "https://img.test/products/op15.webp?_=old";
const NEW: &str = "https://img.test/products/op15.webp?_=new";

fn pictures(dir: &Path) -> HttpPictureFiles {
    let server = Server::start(|_| Reply::status(404));
    HttpPictureFiles::new(dir, server.client()).with_kind("product picture")
}

/// A file named `name` in `dir`, last written an hour ago.
fn written(dir: &Path, name: &str) {
    let path = dir.join(name);
    std::fs::write(&path, b"picture").expect("a file");
    let file = std::fs::File::options()
        .write(true)
        .open(&path)
        .expect("the file");
    let hour_ago = SystemTime::now() - Duration::from_secs(3600);
    file.set_modified(hour_ago).expect("its time");
}

fn sorted(dir: &Path) -> Vec<String> {
    let mut names = listed(dir);
    names.sort();
    names
}

fn clear(files: &HttpPictureFiles, kept: &[String], stop: &StopSignal) -> Removed {
    files.remove_others(&Clearing {
        kept,
        since: SystemTime::now(),
        stop,
    })
}

/// The trial on a copy of the user's data: one copy per check of every product picture, none ever deleted.
#[test]
fn regression_the_copy_under_an_address_no_longer_shown_is_deleted() {
    let dir = folder();
    let files = pictures(dir.path());
    written(dir.path(), &file_name(OLD));
    written(dir.path(), &file_name(NEW));
    let removed = clear(&files, &[NEW.to_owned()], &StopSignal::new());
    assert_eq!(
        removed,
        Removed {
            removed: 1,
            failed: 0
        }
    );
    assert_eq!(listed(dir.path()), [file_name(NEW)]);
    assert!(files.has(NEW) && !files.has(OLD));
}

#[test]
fn test_files_that_are_no_copy_and_copies_saved_since_the_listing_stay() {
    let dir = folder();
    let files = pictures(dir.path());
    let part = format!("{}.x1y2.part", file_name(OLD));
    for name in [part.as_str(), "notes.txt", "desktop.ini"] {
        written(dir.path(), name);
    }
    let since = SystemTime::now() - Duration::from_secs(60);
    written(dir.path(), &file_name(OLD)); // an hour old: goes
    std::fs::write(
        dir.path().join(file_name("https://img.test/fresh.webp")),
        b"p",
    )
    .expect("a file");
    let stop = StopSignal::new();
    let kept = [NEW.to_owned()];
    let removed = files.remove_others(&Clearing {
        kept: &kept,
        since,
        stop: &stop,
    });
    assert_eq!(
        removed,
        Removed {
            removed: 1,
            failed: 0
        }
    );
    let mut expected = vec![part, "notes.txt".to_owned(), "desktop.ini".to_owned()];
    expected.push(file_name("https://img.test/fresh.webp"));
    expected.sort();
    assert_eq!(sorted(dir.path()), expected);
}

#[test]
fn test_a_missing_folder_deletes_nothing_and_a_stop_ends_the_deleting() {
    let dir = folder();
    let missing = pictures(&dir.path().join("none"));
    assert_eq!(
        clear(&missing, &[NEW.to_owned()], &StopSignal::new()),
        Removed::default()
    );
    let files = pictures(dir.path());
    written(dir.path(), &file_name(OLD));
    let stop = StopSignal::new();
    stop.set();
    let (removed, logged) = logs_at(tracing::Level::INFO, || {
        clear(&files, &[NEW.to_owned()], &stop)
    });
    assert_eq!(removed, Removed::default());
    assert_eq!(listed(dir.path()), [file_name(OLD)]);
    assert!(
        logged.contains("deleting old product pictures stopped after 0"),
        "{logged}"
    );
}

#[test]
fn test_a_folder_that_cant_be_listed_is_one_failure_logged() {
    let dir = folder();
    let file = dir.path().join("a file");
    std::fs::write(&file, b"not a folder").expect("a file");
    let (removed, logged) = logs_at(tracing::Level::ERROR, || {
        clear(&pictures(&file), &[NEW.to_owned()], &StopSignal::new())
    });
    assert_eq!(
        removed,
        Removed {
            removed: 0,
            failed: 1
        }
    );
    assert!(logged.contains("the product pictures in "), "{logged}");
    assert!(logged.contains("can't be listed"), "{logged}");
}

/// A copy another program holds open without sharing it can't be deleted: it is logged, counted, and the rest go.
#[cfg(windows)]
#[test]
fn test_a_copy_that_cant_be_deleted_is_logged_and_counted() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = folder();
    let files = pictures(dir.path());
    let other = "https://img.test/other.webp?_=old";
    written(dir.path(), &file_name(OLD));
    written(dir.path(), &file_name(other));
    let held = std::fs::File::options()
        .read(true)
        .share_mode(0)
        .open(dir.path().join(file_name(OLD)))
        .expect("held");
    let (removed, logged) = logs_at(tracing::Level::WARN, || {
        clear(&files, &[NEW.to_owned()], &StopSignal::new())
    });
    drop(held);
    assert_eq!(
        removed,
        Removed {
            removed: 1,
            failed: 1
        }
    );
    assert_eq!(listed(dir.path()), [file_name(OLD)]);
    assert!(
        logged.contains(&format!("{} could not be deleted", file_name(OLD))),
        "{logged}"
    );
}

#[test]
fn unit_only_the_names_file_name_gives_are_a_pictures_copy() {
    use crate::names::is_file_name;
    for url in [OLD, "https://img.test/picture", "https://img.test/a.JPEG"] {
        assert!(is_file_name(&file_name(url)), "{url}");
    }
    let hex = "a".repeat(64);
    for name in [
        format!("{hex}.webp.x.part"),
        format!("{hex}."),
        format!("{hex}.toolong"),
        format!("{}.webp", "a".repeat(63)),
        format!("{}.webp", "A".repeat(64)),
        "desktop.ini".to_owned(),
        hex,
    ] {
        assert!(!is_file_name(&name), "{name}");
    }
}
