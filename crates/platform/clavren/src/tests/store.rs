/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:44.933942
+ Revised: 	2026/12/15 16:30:04.385139
*/

//! Ported from `tests/adapters/test_clavren.py`, "the licence file": only protected bytes reach the disk, every
//! write whole, and the real Windows DPAPI for this account and product only.

use crate::store::{Disk, FileLicenceStore, NeedsWindows};
use bounty_board_licence::{LicenceStore, LicenceStoreError};
use std::{
    fs, io,
    path::Path,
    sync::{Mutex, PoisonError},
};

fn reversing(path: &Path) -> FileLicenceStore {
    let reverse = |data: &[u8]| Ok(data.iter().rev().copied().collect());
    FileLicenceStore::new(path.to_path_buf(), Box::new(reverse), Box::new(reverse))
}

fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).expect("the folder");
    entries
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

#[test]
fn test_nothing_saved_is_none() {
    let folder = tempfile::tempdir().expect("a scratch folder");
    assert_eq!(
        reversing(&folder.path().join("licence.dat")).load(),
        Ok(None)
    );
}

#[test]
fn test_only_protected_bytes_reach_the_disk_and_they_read_back() {
    let folder = tempfile::tempdir().expect("a scratch folder");
    let path = folder.path().join("sub").join("licence.dat");
    let store = reversing(&path);
    store.save(b"secret").expect("saved");
    assert_eq!(fs::read(&path).expect("the file"), b"terces");
    assert_eq!(store.load(), Ok(Some(b"secret".to_vec())));
    store.save(b"newer").expect("saved");
    assert_eq!(store.load(), Ok(Some(b"newer".to_vec())));
    assert_eq!(
        names(&folder.path().join("sub")),
        ["licence.dat"],
        "no temporary file left behind"
    );
}

fn fail(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::Error::new(io::ErrorKind::PermissionDenied, "denied"))
}

#[test]
fn test_a_failed_write_leaves_no_temporary_file_and_the_old_one_whole() {
    let folder = tempfile::tempdir().expect("a scratch folder");
    let path = folder.path().join("licence.dat");
    reversing(&path).save(b"old").expect("saved");
    let store = reversing(&path).with_disk(Disk {
        replace: fail,
        ..Disk::REAL
    });
    let error = store.save(b"new").expect_err("the swap failed");
    assert!(
        matches!(&error, LicenceStoreError::Failed(why) if why.contains("can't be saved")),
        "{error}"
    );
    assert_eq!(names(folder.path()), ["licence.dat"]);
    assert_eq!(store.load(), Ok(Some(b"old".to_vec())));
}

#[test]
fn unit_a_protection_that_fails_saves_nothing() {
    let folder = tempfile::tempdir().expect("a scratch folder");
    let path = folder.path().join("licence.dat");
    let refuse = |_: &[u8]| Err(io::Error::other("DPAPI refused"));
    let store = FileLicenceStore::new(path, Box::new(refuse), Box::new(refuse));
    let error = store.save(b"x").expect_err("not protected");
    assert!(error.to_string().contains("DPAPI refused"), "{error}");
    assert!(names(folder.path()).is_empty());
}

static ORDER: Mutex<Vec<&str>> = Mutex::new(Vec::new());

fn note(step: &'static str) {
    ORDER
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(step);
}

#[test]
fn test_the_licence_is_on_disk_before_it_replaces_the_old_one() {
    // Without the flush a power cut after the swap could leave an empty licence file (and a lost device key).
    let folder = tempfile::tempdir().expect("a scratch folder");
    let disk = Disk {
        sync: |file| {
            note("fsync");
            file.sync_all()
        },
        replace: |from, to| {
            note("replace");
            fs::rename(from, to)
        },
        ..Disk::REAL
    };
    reversing(&folder.path().join("licence.dat"))
        .with_disk(disk)
        .save(b"secret")
        .expect("saved");
    assert_eq!(
        *ORDER.lock().unwrap_or_else(PoisonError::into_inner),
        ["fsync", "replace"]
    );
}

#[test]
fn test_a_file_that_cant_be_read_is_unreadable_not_missing() {
    let folder = tempfile::tempdir().expect("a scratch folder");
    let path = folder.path().join("licence.dat");
    fs::create_dir(&path).expect("a folder"); // reading a folder fails like a file held open
    let error = reversing(&path).load().expect_err("unreadable");
    assert!(
        matches!(&error, LicenceStoreError::Unreadable(why) if why.contains("licence.dat")),
        "{error}"
    );
}

#[test]
fn test_a_file_that_cant_be_unprotected_is_an_error() {
    let folder = tempfile::tempdir().expect("a scratch folder");
    let path = folder.path().join("licence.dat");
    fs::write(&path, b"x").expect("written");
    let refuse = |_: &[u8]| Err(io::Error::other("the data is invalid"));
    let error = FileLicenceStore::new(path, Box::new(refuse), Box::new(refuse))
        .load()
        .expect_err("refused");
    assert!(
        matches!(&error, LicenceStoreError::Failed(why) if why.contains("can't be unprotected")),
        "{error}"
    );
}

#[cfg(windows)]
#[test]
fn test_dpapi_protects_for_this_account_and_this_product_only() {
    let folder = tempfile::tempdir().expect("a scratch folder");
    let path = folder.path().join("licence.dat");
    let store = FileLicenceStore::for_windows(path.clone(), "bounty-board").expect("Windows");
    store.save(br#"{"device_key": "secret"}"#).expect("saved");
    let on_disk = fs::read(&path).expect("the file");
    assert!(!on_disk.windows(6).any(|window| window == b"secret"));
    assert_eq!(
        store.load(),
        Ok(Some(br#"{"device_key": "secret"}"#.to_vec()))
    );
    let other = FileLicenceStore::for_windows(path, "avalio-lite").expect("Windows");
    assert!(matches!(other.load(), Err(LicenceStoreError::Failed(_))));
}

#[cfg(windows)]
#[test]
fn test_damaged_protected_data_is_refused() {
    let error = crate::dpapi::DpapiProtector::new("bounty-board")
        .unprotect(b"not dpapi")
        .expect_err("refused");
    // DpapiProtector("bounty-board").unprotect(b"not dpapi") in the Python app
    let text = error.to_string();
    assert_eq!(text, "[Errno 87] DPAPI refused the licence data");
    let folder = tempfile::tempdir().expect("a scratch folder");
    let path = folder.path().join("licence.dat");
    fs::write(&path, b"not dpapi").expect("written");
    let store = FileLicenceStore::for_windows(path.clone(), "bounty-board").expect("Windows");
    let error = store.load().expect_err("refused");
    assert_eq!(
        error,
        LicenceStoreError::Failed(format!("{} can't be unprotected: {text}", path.display()))
    );
}

#[test]
fn unit_a_dpapi_refusal_reads_as_the_python_apps_oserror() {
    // str(OSError(13, "DPAPI refused the licence data")) in Python
    let error = crate::dpapi::refused(Some(13));
    assert_eq!(
        error.to_string(),
        "[Errno 13] DPAPI refused the licence data"
    );
    assert_eq!(error.kind(), io::Error::from_raw_os_error(13).kind());
    // an HRESULT, as ctypes.GetLastError() gives it: signed
    assert_eq!(
        crate::dpapi::refused(Some(0x8009_000B_u32.cast_signed())).to_string(),
        "[Errno -2146893813] DPAPI refused the licence data"
    );
    assert_eq!(
        crate::dpapi::refused(None).to_string(),
        "[Errno 0] DPAPI refused the licence data"
    );
}

#[test]
fn test_the_store_needs_windows() {
    let folder = tempfile::tempdir().expect("a scratch folder");
    let refused =
        FileLicenceStore::for_os("linux", folder.path().join("licence.dat"), "bounty-board");
    let error = refused.err().expect("refused");
    assert_eq!(error, NeedsWindows);
    assert!(error.to_string().contains("Windows"));
    assert_eq!(
        FileLicenceStore::for_windows(folder.path().join("l.dat"), "x").is_ok(),
        cfg!(windows)
    );
}

#[test]
fn unit_a_folder_that_cant_be_made_is_a_failed_save() {
    let folder = tempfile::tempdir().expect("a scratch folder");
    fs::write(folder.path().join("taken"), b"a file").expect("written");
    let store = reversing(&folder.path().join("taken").join("licence.dat"));
    let error = store.save(b"x").expect_err("no folder");
    assert!(error.to_string().contains("can't be saved"), "{error}");
}

#[cfg(windows)]
static HELD: Mutex<Option<fs::File>> = Mutex::new(None);

#[cfg(windows)]
#[test]
fn unit_a_temporary_file_that_cant_be_removed_is_logged() {
    use bounty_board_core::log_capture::logs_at;
    use std::os::windows::fs::OpenOptionsExt;
    let folder = tempfile::tempdir().expect("a scratch folder");
    let hold_then_fail = |from: &Path, _: &Path| {
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(from)?;
        *HELD.lock().unwrap_or_else(PoisonError::into_inner) = Some(held);
        Err(io::Error::other("swap refused"))
    };
    let store = reversing(&folder.path().join("licence.dat")).with_disk(Disk {
        replace: hold_then_fail,
        ..Disk::REAL
    });
    let (outcome, logged) = logs_at(tracing::Level::WARN, || store.save(b"x"));
    HELD.lock().unwrap_or_else(PoisonError::into_inner).take();
    assert!(outcome.is_err());
    assert!(logged.contains("couldn't remove"), "{logged}");
}

#[test]
fn regression_a_save_without_random_bytes_fails_as_an_error() {
    // The temporary file's name is random: without random bytes the save fails, as the Python app's did, and
    // the old licence stays.
    let folder = tempfile::tempdir().expect("a scratch folder");
    let path = folder.path().join("licence.dat");
    reversing(&path).save(b"old").expect("saved");
    let store = reversing(&path).with_disk(Disk {
        random: |_| Err(getrandom::Error::UNSUPPORTED),
        ..Disk::REAL
    });
    let error = store.save(b"new").expect_err("no random bytes");
    let LicenceStoreError::Failed(reason) = error else {
        panic!("not a failed save: {error:?}");
    };
    assert!(
        reason.contains("can't be saved: no random bytes"),
        "{reason}"
    );
    assert_eq!(store.load(), Ok(Some(b"old".to_vec())));
    assert_eq!(names(folder.path()), ["licence.dat"]);
}
