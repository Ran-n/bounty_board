/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:53.535435
+ Revised: 	2026/12/22 15:49:30.779814
*/

//! The 0.x update helper's swap on real folders (`tests/adapters/windows/test_update_install.py`, the `finish`
//! cases): the new version copied in and started, and every failure (the app not quitting, the folder held open,
//! a copy cut halfway) putting the old version back untouched, recording why and starting it.

use super::{
    fakes::{MemoryRegistry, RecordingSpawner, locked},
    update_world::TestWorld,
};
use crate::{
    installed::{UNINSTALL_KEY, record_version},
    packaged::UPDATED_ENV,
    process::Launch,
    registry::RegKey,
    update::{DETACHED, FinishJob, MOVE_TRIES, SystemWorld, UpdateWorld, finish, previous_of},
};
use bounty_board_core::log_capture::logs_at;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tracing::Level;

/// Every file under `folder`, by its path inside it.
pub(super) fn tree(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut stack = vec![folder.to_path_buf()];
    while let Some(next) = stack.pop() {
        for entry in fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let inside = path
                    .strip_prefix(folder)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                found.insert(inside, fs::read(&path).unwrap());
            }
        }
    }
    found
}

/// An installed old version and an unpacked new one, as a 0.x update leaves them.
struct Folders {
    _root: tempfile::TempDir,
    job: FinishJob,
}

impl Folders {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let target = root.path().join("apps").join("Bounty Board");
        fs::create_dir_all(target.join("data")).unwrap();
        fs::write(target.join("bounty-board.exe"), b"MZ old").unwrap();
        fs::write(target.join("data").join("app.so"), b"old code").unwrap();
        let new = root
            .path()
            .join("data")
            .join("updates")
            .join("0.17.0")
            .join("app");
        fs::create_dir_all(new.join("data")).unwrap();
        fs::write(new.join("bounty-board.exe"), b"MZ new").unwrap();
        fs::write(new.join("data").join("app.so"), b"new code").unwrap();
        fs::write(new.join("python312.dll"), b"dll").unwrap();
        let result_file = root.path().join("data").join("updates").join("result.json");
        let job = FinishJob {
            target,
            new,
            old_version: "0.16.1".to_owned(),
            pid: 4242,
            result_file,
        };
        Self { _root: root, job }
    }

    fn result(&self) -> Value {
        serde_json::from_str(&fs::read_to_string(&self.job.result_file).unwrap()).unwrap()
    }
}

fn world() -> TestWorld {
    TestWorld::new(RecordingSpawner::new())
}

fn started(world: &TestWorld) -> Vec<Launch> {
    world.spawner.starts()
}

fn exe(folder: &Path) -> String {
    folder.join("bounty-board.exe").display().to_string()
}

#[test]
fn test_a_swap_records_the_new_version_for_windows_before_starting_it() {
    let folders = Folders::new();
    let world = world();
    assert_eq!(finish(&folders.job, &world), 0);
    assert_eq!(
        *locked(&world.recorded),
        [(folders.job.target.clone(), "0.17.0".to_owned())]
    );
    assert_eq!(started(&world).len(), 1);
}

#[test]
fn test_a_failed_swap_records_no_version() {
    let folders = Folders::new();
    let world = world().never_quitting();
    assert_eq!(finish(&folders.job, &world), 1);
    assert!(locked(&world.recorded).is_empty());
}

#[test]
fn test_the_helper_records_through_the_installers_registry_entry() {
    let registry = MemoryRegistry::new();
    let folder = r"C:\Apps\Bounty Board";
    registry.set(RegKey::user(UNINSTALL_KEY), "InstallLocation", folder);
    let world = SystemWorld::new(RecordingSpawner::new(), registry.clone());
    assert_eq!(world.uninstall_key, UNINSTALL_KEY);
    world.record(Path::new(r"C:\Apps\Bounty Board\app"), "0.17.0");
    assert_eq!(
        registry
            .value(RegKey::user(UNINSTALL_KEY), "DisplayVersion")
            .as_deref(),
        Some("0.17.0")
    );
    let again = MemoryRegistry::new();
    again.set(RegKey::user(UNINSTALL_KEY), "InstallLocation", folder);
    assert!(record_version(
        again.as_ref(),
        UNINSTALL_KEY,
        Path::new(r"C:\Apps\Bounty Board\app"),
        "0.17.0"
    ));
}

#[test]
fn test_a_swap_puts_the_new_files_in_place_keeps_the_old_aside_and_starts_the_new_one() {
    let folders = Folders::new();
    let (target, new) = (&folders.job.target, &folders.job.new);
    let old = tree(target);
    let world = world();
    assert_eq!(finish(&folders.job, &world), 0);
    assert_eq!(tree(target), tree(new));
    assert_eq!(tree(&previous_of(target)), old);
    let [start] = started(&world).try_into().unwrap();
    assert_eq!(start.argv(), [exe(target)]);
    assert_eq!(start.cwd.as_deref(), Some(target.as_path()));
    assert_eq!(start.env_value(UPDATED_ENV), Some("0.16.1"));
    assert_eq!(start.flags, DETACHED);
    assert!(!folders.job.result_file.exists());
}

#[test]
fn test_the_new_version_starts_with_none_of_this_pythons_settings() {
    let _one = super::fakes::locked(&super::fakes::ENVIRONMENT);
    let set = [
        ("PYTHONHOME", "C:/old"),
        ("PYTHONPATH", "C:/old/app.zip"),
        ("FLET_SERVER_PORT", "1234"),
        ("BOUNTY_BOARD_HOME", "C:/home"),
    ];
    for (name, value) in set {
        // SAFETY: the tests that set these hold ENVIRONMENT, and take them out again below.
        unsafe { std::env::set_var(name, value) };
    }
    let folders = Folders::new();
    let world = world();
    finish(&folders.job, &world);
    for (name, _) in set {
        // SAFETY: as above.
        unsafe { std::env::remove_var(name) };
    }
    let start = &started(&world)[0];
    for name in ["PYTHONHOME", "PYTHONPATH", "FLET_SERVER_PORT"] {
        assert_eq!(start.env_value(name), None, "{name}");
    }
    assert_eq!(start.env_value("BOUNTY_BOARD_HOME"), Some("C:/home"));
}

#[test]
fn test_an_app_that_never_quits_leaves_everything_and_starts_the_old_version() {
    let folders = Folders::new();
    let target = &folders.job.target;
    let old = tree(target);
    let world = world().never_quitting();
    assert_eq!(finish(&folders.job, &world), 1);
    assert_eq!(tree(target), old);
    assert!(!previous_of(target).exists());
    let recorded = folders.result();
    assert_eq!(
        (recorded["ok"].as_bool(), recorded["version"].as_str()),
        (Some(false), Some("0.17.0"))
    );
    assert_eq!(recorded["problem"], "busy");
    let [start] = started(&world).try_into().unwrap();
    assert_eq!(start.argv(), [exe(target)]);
    assert_eq!(start.env_value(UPDATED_ENV), None);
}

#[test]
fn test_a_copy_failing_halfway_restores_the_old_folder_byte_for_byte() {
    let folders = Folders::new();
    let target = &folders.job.target;
    let old = tree(target);
    let mut world = world();
    world.copy_tree = Some(Box::new(|_, to| {
        fs::create_dir(to)?;
        fs::write(to.join("bounty-board.exe"), b"MZ ne")?;
        Err(io::Error::other("No space left on device"))
    }));
    assert_eq!(finish(&folders.job, &world), 1);
    assert_eq!(tree(target), old);
    assert!(!previous_of(target).exists());
    assert_eq!(folders.result()["problem"], "copy");
    assert_eq!(started(&world)[0].argv(), [exe(target)]);
}

fn in_use() -> io::Error {
    io::Error::from_raw_os_error(32)
}

#[test]
fn test_a_refused_move_is_tried_again_then_recorded_with_the_folder_untouched() {
    let folders = Folders::new();
    let target = &folders.job.target;
    let old = tree(target);
    let mut world = world();
    world.rename = Some(Box::new(|_, _, _| Err(in_use())));
    assert_eq!(finish(&folders.job, &world), 1);
    assert_eq!(tree(target), old);
    assert_eq!(locked(&world.pauses).len(), MOVE_TRIES as usize - 1);
    let recorded = folders.result();
    assert_eq!(recorded["problem"], "busy");
    assert!(
        recorded["detail"]
            .as_str()
            .unwrap()
            .contains("being used by another process"),
        "{recorded}"
    );
}

#[test]
fn test_a_move_refused_for_a_moment_still_succeeds() {
    let folders = Folders::new();
    let refusals = Arc::new(Mutex::new(2));
    let mut world = world();
    let left = refusals.clone();
    world.rename = Some(Box::new(move |_, _, real| {
        let mut left = locked(&left);
        if *left > 0 {
            *left -= 1;
            return Err(in_use());
        }
        real()
    }));
    assert_eq!(finish(&folders.job, &world), 0);
    assert_eq!(tree(&folders.job.target), tree(&folders.job.new));
}

#[test]
fn unit_a_move_refused_for_another_reason_is_not_tried_again() {
    let folders = Folders::new();
    let mut world = world();
    world.rename = Some(Box::new(|_, _, _| {
        Err(io::Error::from(io::ErrorKind::NotFound))
    }));
    assert_eq!(finish(&folders.job, &world), 1);
    assert!(locked(&world.pauses).is_empty());
    assert_eq!(folders.result()["problem"], "busy");
}

#[test]
fn test_a_previous_folder_left_from_an_earlier_update_is_replaced() {
    let folders = Folders::new();
    let stale = previous_of(&folders.job.target);
    fs::create_dir(&stale).unwrap();
    fs::write(stale.join("ancient.dll"), b"x").unwrap();
    assert_eq!(finish(&folders.job, &world()), 0);
    assert!(!stale.join("ancient.dll").exists());
    assert_eq!(fs::read(stale.join("bounty-board.exe")).unwrap(), b"MZ old");
}

#[test]
fn test_when_even_the_old_version_cant_start_it_is_logged() {
    let folders = Folders::new();
    let world = TestWorld::new(RecordingSpawner::failing(io::ErrorKind::NotFound)).never_quitting();
    let (code, logs) = logs_at(Level::ERROR, || finish(&folders.job, &world));
    assert_eq!(code, 1);
    assert!(logs.contains("could not start the old version"), "{logs}");
}

#[test]
fn test_when_the_old_folder_cant_be_put_back_the_old_version_starts_from_where_it_is() {
    let folders = Folders::new();
    let calls = Arc::new(Mutex::new(0));
    let mut world = world();
    let counted = calls.clone();
    world.rename = Some(Box::new(move |_, _, real| {
        let mut calls = locked(&counted);
        *calls += 1;
        if *calls > 1 {
            Err(io::Error::from(io::ErrorKind::PermissionDenied))
        } else {
            real()
        }
    }));
    world.copy_tree = Some(Box::new(|_, _| Err(io::Error::other("copy"))));
    let (code, logs) = logs_at(Level::ERROR, || finish(&folders.job, &world));
    assert_eq!(code, 1);
    assert_eq!(
        started(&world)[0].argv(),
        [exe(&previous_of(&folders.job.target))]
    );
    assert!(
        logs.contains("could not put the old version back"),
        "{logs}"
    );
}

#[test]
fn unit_a_new_version_windows_wont_start_puts_the_old_one_back() {
    let folders = Folders::new();
    let old = tree(&folders.job.target);
    let world = TestWorld::new(RecordingSpawner::failing(io::ErrorKind::PermissionDenied));
    assert_eq!(finish(&folders.job, &world), 1);
    assert_eq!(tree(&folders.job.target), old);
    assert_eq!(folders.result()["problem"], "busy");
    assert!(
        locked(&world.recorded).is_empty(),
        "the record keeps the old version"
    );
}

#[test]
fn test_the_old_folder_keeps_working_after_a_real_copy() {
    let folders = Folders::new();
    assert_eq!(finish(&folders.job, &world()), 0);
    assert_eq!(
        fs::read(folders.job.target.join("python312.dll")).unwrap(),
        b"dll"
    );
    fs::remove_dir_all(previous_of(&folders.job.target)).unwrap();
}

#[test]
fn test_a_failure_that_cant_be_recorded_is_logged() {
    let mut folders = Folders::new();
    let blocker = folders.job.result_file.parent().unwrap().join("in-the-way");
    fs::create_dir_all(blocker.parent().unwrap()).unwrap();
    fs::write(&blocker, b"a file").unwrap();
    folders.job.result_file = blocker.join("result.json");
    let world = world().never_quitting();
    let (code, logs) = logs_at(Level::ERROR, || finish(&folders.job, &world));
    assert_eq!(code, 1);
    assert!(
        logs.contains("could not record the failed update"),
        "{logs}"
    );
}

#[test]
fn unit_a_stale_previous_folder_that_wont_go_stops_the_swap() {
    let folders = Folders::new();
    let stale: PathBuf = previous_of(&folders.job.target);
    fs::create_dir(&stale).unwrap();
    let held = stale.join("held.dll");
    fs::write(&held, b"x").unwrap();
    let _handle = super::update_install::held(&held);
    assert_eq!(finish(&folders.job, &world()), 1);
    assert_eq!(folders.result()["problem"], "busy");
}
