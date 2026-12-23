/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:40:15.163760
+ Revised: 	2026/12/23 00:03:29.449373
*/

//! The tile cache held in bounds: unfinished writes of an earlier run, tiles not written for months and, past the
//! size limit, the oldest tiles are deleted; anything else is left alone.

use super::{base, light, png, tiles};
use crate::tidy::{Bounds, tidy};
use bounty_board_http::testing::{Reply, Server};
use bounty_board_map::TileSource;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const MINUTE: Duration = Duration::from_secs(60);
const DAY: Duration = Duration::from_secs(86_400);

/// A file of `size` bytes at `dir/name`, written `age` ago.
fn file(dir: &Path, name: &str, size: usize, age: Duration) -> PathBuf {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, vec![7_u8; size]).unwrap();
    let file = std::fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(SystemTime::now() - age).unwrap();
    path
}

#[test]
fn regression_unfinished_writes_and_long_unshown_tiles_are_deleted_and_the_rest_kept() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path();
    let old_part = file(
        cache,
        "World_Light_Gray_Base/12/2034/1500.Xy9Ab1.part",
        10,
        11 * MINUTE,
    );
    let new_part = file(
        cache,
        "World_Light_Gray_Base/12/2034/1501.Zz1Cd2.part",
        10,
        MINUTE,
    );
    let unshown = file(cache, "World_Dark_Gray_Base/10/5/5.tile", 10, 91 * DAY);
    let stale = file(cache, "World_Dark_Gray_Base/10/5/6.tile", 10, 45 * DAY);
    let foreign = file(cache, "notes.txt", 10, 400 * DAY);
    let done = tidy(cache, &Bounds::default(), SystemTime::now());
    assert!(!old_part.exists() && !unshown.exists());
    assert!(new_part.exists(), "a write under way is left alone");
    assert!(stale.exists(), "a stale tile is still used offline");
    assert!(foreign.exists(), "only the cache's own files are deleted");
    assert_eq!((done.removed, done.failed, done.kept), (2, 0, 10));
}

#[test]
fn regression_past_the_size_limit_the_oldest_tiles_go_first() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path();
    let made: Vec<PathBuf> = (1..=5_u32)
        .map(|minutes| {
            file(
                cache,
                &format!("World_Light_Gray_Base/9/1/{minutes}.tile"),
                1000,
                MINUTE * minutes,
            )
        })
        .collect();
    let bounds = Bounds {
        limit: 2500,
        ..Bounds::default()
    };
    let done = tidy(cache, &bounds, SystemTime::now());
    let left: Vec<bool> = made.iter().map(|path| path.exists()).collect();
    assert_eq!(
        left,
        [true, true, false, false, false],
        "the two newest stay"
    );
    assert_eq!((done.removed, done.kept), (3, 2000));
}

#[test]
fn unit_a_cache_with_no_folder_yet_is_tidy() {
    let dir = tempfile::tempdir().unwrap();
    let done = tidy(
        &dir.path().join("map_tiles"),
        &Bounds::default(),
        SystemTime::now(),
    );
    assert_eq!((done.removed, done.failed, done.kept), (0, 0, 0));
}

#[test]
fn regression_the_first_tile_kept_in_a_run_tidies_the_cache() {
    let server = Server::start(|_| Reply::ok(png([9, 9, 9])));
    let dir = tempfile::tempdir().unwrap();
    let crashed = file(
        dir.path(),
        "World_Light_Gray_Base/4/3/2.Ab12Cd.part",
        10,
        20 * MINUTE,
    );
    let unshown = file(
        dir.path(),
        "World_Light_Gray_Base/4/3/1.tile",
        10,
        120 * DAY,
    );
    let source = tiles(&base(&server), dir.path()).with_cache_limit(u64::MAX);
    source.tile(light(4, 3, 3)).expect("fetched");
    assert!(!crashed.exists() && !unshown.exists());
    assert!(
        source.path_for(light(4, 3, 3)).is_file(),
        "the new tile is kept"
    );
}

/// A file that Windows won't delete while it is held open without delete sharing: a sharing refusal no privilege
/// lifts.
#[cfg(windows)]
#[test]
fn regression_a_tile_that_cant_be_deleted_is_logged_counted_and_left() {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    let dir = tempfile::tempdir().unwrap();
    let unshown = file(dir.path(), "World_Dark_Gray_Base/10/5/5.tile", 10, 91 * DAY);
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&unshown)
        .unwrap();
    let (done, logs) = bounty_board_core::log_capture::logs_at(tracing::Level::WARN, || {
        tidy(dir.path(), &Bounds::default(), SystemTime::now())
    });
    drop(held);
    assert_eq!((done.removed, done.failed), (0, 1));
    assert!(unshown.exists(), "left for the next tidy");
    assert!(logs.contains("can't be deleted"), "{logs}");
}
