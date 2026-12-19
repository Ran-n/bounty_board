/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:22.901050
+ Revised: 	2026/12/15 15:49:05.380210
*/

//! `tests/adapters/test_picture_files_concurrency.py`: private temp files, and the overall download deadline.

use super::files::{URL, files, folder, host, listed, png};
use super::server::Answer;
use crate::fetch::{Limits, fetch_picture};
use crate::files::Persist;
use bounty_board_core::pictures::PictureFiles;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// A rename that records the temp file's name (Python's spy on `Path.replace`), then renames.
fn spying(seen: &Arc<Mutex<Vec<String>>>) -> Persist {
    let seen = Arc::clone(seen);
    Arc::new(move |partial, target| {
        let name = partial.path().file_name().unwrap_or_default();
        seen.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(name.to_string_lossy().into_owned());
        partial
            .persist(target)
            .map(drop)
            .map_err(|error| error.error)
    })
}

/// Both threads wrote <hash>.part: one's replace() could take the other's half-written bytes or fail.
#[test]
fn regression_downloads_of_one_url_do_not_share_a_temp_file() {
    let (dir, server) = (folder(), host(|| Answer::status(200).body(&png())));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let files = files(&server, dir.path()).with_persist(spying(&seen));
    assert!(files.download(URL).is_ok() && files.download(URL).is_ok());
    let seen = seen.lock().unwrap_or_else(PoisonError::into_inner).clone();
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert_ne!(seen[0], seen[1]);
    assert!(seen.iter().all(|name| name.ends_with(".part")), "{seen:?}");
    assert_eq!(std::fs::read(files.path_for(URL)).ok(), Some(png()));
    let pictures = dir.path().join("pictures");
    assert!(!listed(&pictures).iter().any(|name| name.ends_with(".part")));
}

#[test]
fn test_a_failed_replace_leaves_no_temp_file() {
    let (dir, server) = (folder(), host(|| Answer::status(200).body(&png())));
    let fail: Persist = Arc::new(|_, _| {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "in use",
        ))
    });
    let files = files(&server, dir.path()).with_persist(fail);
    let error = files.download(URL).err().map(|error| error.to_string());
    assert!(error.is_some_and(|error| error.ends_with(": in use")));
    let pictures = dir.path().join("pictures");
    assert!(pictures.is_dir() && listed(&pictures).is_empty());
}

/// The real rename onto a folder where the picture should go fails, and leaves only that folder.
#[test]
fn unit_a_rename_onto_a_folder_leaves_no_temp_file() {
    let (dir, server) = (folder(), host(|| Answer::status(200).body(&png())));
    let files = files(&server, dir.path());
    let target = files.path_for(URL);
    assert!(std::fs::create_dir_all(&target).is_ok());
    assert!(files.download(URL).is_err());
    let name = target
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    assert_eq!(listed(&dir.path().join("pictures")), [name]);
}

/// Only each read had a timeout: a server sending a byte at a time could hold the download for ever.
#[test]
fn regression_a_trickling_server_hits_the_overall_deadline() {
    let server = host(|| {
        Answer::status(200)
            .body(b"xxxxx")
            .trickle(Duration::from_millis(50))
    });
    let limits = Limits {
        deadline: Duration::from_millis(80),
        ..Limits::default()
    };
    let found = fetch_picture(&server.proxied(), URL, &limits);
    let error = found
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert_eq!(error, "took longer than 0.08 s");
}
