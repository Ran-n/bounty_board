/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:55.924887
+ Revised: 	2026/12/16 00:14:08.797651
*/

//! Writing the files beside an asset all or nothing: one that can't be placed takes back the others.

use crate::files::{Placed, undo, write_all_beside};
use bounty_board_update::names::{TARGET, asset_name, current_version};
use std::fs;

fn asset(name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(name);
    fs::write(&path, b"MZ").unwrap();
    (folder, path)
}

fn portable() -> String {
    asset_name(current_version(), TARGET)
}

#[test]
fn regression_a_signature_that_cannot_be_placed_takes_back_what_was_placed() {
    let (folder, path) = asset(&portable());
    let first = folder.path().join("first.txt");
    fs::write(&first, b"kept").unwrap();
    fs::create_dir(folder.path().join("second.txt")).unwrap();
    fs::write(folder.path().join("second.txt").join("inside"), b"x").unwrap();
    let error = write_all_beside(
        &path,
        vec![
            ("first.txt".to_owned(), "new".to_owned()),
            ("third.txt".to_owned(), "new".to_owned()),
            ("second.txt".to_owned(), "new".to_owned()),
        ],
    )
    .unwrap_err();
    assert!(
        error.contains("couldn't be read to keep it") || error.contains("couldn't be written"),
        "{error}"
    );
    assert_eq!(fs::read(&first).unwrap(), b"kept");
    assert!(!folder.path().join("third.txt").exists());
}

#[test]
fn regression_a_rename_that_fails_puts_back_what_it_replaced() {
    let (folder, path) = asset(&portable());
    let first = folder.path().join("first.txt");
    fs::write(&first, b"kept").unwrap();
    // A file held open with read sharing only can be read, but not replaced by a rename, on Windows.
    let held = folder.path().join("held.txt");
    fs::write(&held, b"held").unwrap();
    let _handle = hold(&held);
    let result = write_all_beside(
        &path,
        vec![
            ("first.txt".to_owned(), "new".to_owned()),
            ("third.txt".to_owned(), "new".to_owned()),
            ("held.txt".to_owned(), "new".to_owned()),
        ],
    );
    if cfg!(windows) {
        let error = result.unwrap_err();
        assert!(error.contains("held.txt couldn't be written"), "{error}");
        assert_eq!(fs::read(&first).unwrap(), b"kept");
        assert!(!folder.path().join("third.txt").exists());
    }
}

#[cfg(windows)]
fn hold(path: &std::path::Path) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(path)
        .unwrap()
}

#[cfg(not(windows))]
fn hold(path: &std::path::Path) -> fs::File {
    fs::File::open(path).unwrap()
}

#[test]
fn unit_a_folder_that_isnt_there_signs_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let asset = folder.path().join("gone").join(portable());
    let error = write_all_beside(&asset, vec![("a.txt".to_owned(), "x".to_owned())]).unwrap_err();
    assert!(error.contains("a.txt couldn't be written"), "{error}");
}

#[test]
fn unit_a_file_that_cant_be_taken_back_is_named_in_the_message() {
    let folder = tempfile::tempdir().unwrap();
    // A folder where each placed file was: it can be neither deleted as a file nor written over.
    let (new, replacing) = (folder.path().join("new.txt"), folder.path().join("old.txt"));
    fs::create_dir(&new).unwrap();
    fs::create_dir(&replacing).unwrap();
    let placed = [
        Placed {
            path: new.clone(),
            before: None,
        },
        Placed {
            path: replacing.clone(),
            before: Some(b"kept".to_vec()),
        },
    ];
    let failed = folder.path().join("held.txt");
    let message = undo(&placed, &failed, &std::io::Error::other("in use"));
    assert!(
        message.starts_with(&format!(
            "{} couldn't be written: in use; ",
            failed.display()
        )),
        "{message}"
    );
    for path in [new, replacing] {
        assert!(
            message.contains(&format!("{} couldn't be taken back: ", path.display())),
            "{message}"
        );
    }
}
