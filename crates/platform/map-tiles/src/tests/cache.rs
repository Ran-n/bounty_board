/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:34.980782
+ Revised: 	2026/12/20 01:11:43.137146
*/

//! The disk cache: a fresh kept tile asks nothing, an old one is fetched again (and still used offline), and a
//! kept file that can't be read or kept is logged, never fatal.

use super::fetch::nowhere;
use super::{base, light, png, tiles};
use bounty_board_core::log_capture::logs_at;
use bounty_board_http::testing::{Reply, Server};
use bounty_board_map::TileSource;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, SystemTime};

/// A server whose every answer is a tile one shade lighter than the last.
fn brightening() -> Server {
    let shade = Arc::new(AtomicU8::new(0));
    Server::start(move |_| {
        let next = shade.fetch_add(1, Ordering::AcqRel) + 1;
        Reply::ok(png([next, next, next]))
    })
}

#[test]
fn unit_a_kept_tile_is_used_without_asking() {
    let server = brightening();
    let dir = tempfile::tempdir().expect("a scratch folder");
    let source = tiles(&base(&server), dir.path());
    let first = source.tile(light(4, 3, 3)).expect("fetched");
    let again = source.tile(light(4, 3, 3)).expect("kept");
    assert_eq!(first, again);
    assert_eq!(server.total(), 1);
}

#[test]
fn unit_an_old_kept_tile_is_fetched_again_and_replaced() {
    let server = brightening();
    let dir = tempfile::tempdir().expect("a scratch folder");
    let source = tiles(&base(&server), dir.path()).with_max_age(Duration::ZERO);
    assert_eq!(source.tile(light(4, 3, 3)).expect("fetched").rgba[0], 1);
    assert_eq!(
        source.tile(light(4, 3, 3)).expect("fetched again").rgba[0],
        2
    );
    assert_eq!(server.total(), 2);
    let kept = std::fs::read(source.path_for(light(4, 3, 3))).expect("kept");
    assert_eq!(kept, png([2, 2, 2]));
}

#[test]
fn unit_offline_an_old_kept_tile_is_still_used() {
    let server = brightening();
    let dir = tempfile::tempdir().expect("a scratch folder");
    tiles(&base(&server), dir.path())
        .tile(light(4, 3, 3))
        .expect("fetched while online");
    let offline = tiles(&nowhere(), dir.path()).with_max_age(Duration::ZERO);
    assert_eq!(
        offline.tile(light(4, 3, 3)).expect("the kept copy").rgba[0],
        1
    );
}

#[test]
fn unit_a_kept_tile_that_no_longer_decodes_is_fetched_again() {
    let server = brightening();
    let dir = tempfile::tempdir().expect("a scratch folder");
    let source = tiles(&base(&server), dir.path());
    let path = source.path_for(light(4, 3, 3));
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    std::fs::write(&path, b"half a tile").expect("a broken kept tile");
    let (tile, log) = logs_at(tracing::Level::WARN, || source.tile(light(4, 3, 3)));
    assert_eq!(tile.expect("fetched again").rgba[0], 1);
    assert!(log.contains("is unreadable, fetching it again"), "{log}");
    assert!(log.contains("bounty_board::map_tiles"), "{log}");
    assert_eq!(std::fs::read(&path).expect("kept again"), png([1, 1, 1]));
}

#[test]
fn unit_a_tile_that_cant_be_kept_is_still_given() {
    let server = brightening();
    let dir = tempfile::tempdir().expect("a scratch folder");
    let blocked = dir.path().join("cache");
    std::fs::write(&blocked, b"a file where the cache folder goes").expect("the blocker");
    let source = tiles(&base(&server), &blocked);
    let (tile, log) = logs_at(tracing::Level::ERROR, || source.tile(light(4, 3, 3)));
    assert_eq!(tile.expect("given anyway").rgba[0], 1);
    assert!(log.contains("tile 4/3/3 can't be kept at"), "{log}");
}

#[test]
fn unit_a_kept_tile_that_cant_be_read_is_fetched() {
    let server = brightening();
    let dir = tempfile::tempdir().expect("a scratch folder");
    let source = tiles(&base(&server), dir.path());
    // A folder where the tile's file goes: it can be neither read nor replaced.
    std::fs::create_dir_all(source.path_for(light(4, 3, 3))).expect("the folder");
    let (tile, log) = logs_at(tracing::Level::WARN, || source.tile(light(4, 3, 3)));
    assert_eq!(tile.expect("fetched").rgba[0], 1);
    assert!(log.contains("can't be read"), "{log}");
    assert!(log.contains("can't be kept at"), "{log}");
}

/// A file another program holds open, letting others read it only, can't be deleted or replaced on Windows.
#[cfg(windows)]
#[test]
fn unit_an_unreadable_kept_tile_that_cant_be_deleted_is_logged() {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    let server = brightening();
    let dir = tempfile::tempdir().expect("a scratch folder");
    let source = tiles(&base(&server), dir.path());
    let path = source.path_for(light(4, 3, 3));
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    std::fs::write(&path, b"half a tile").expect("a broken kept tile");
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&path)
        .expect("held open");
    let (tile, log) = logs_at(tracing::Level::WARN, || source.tile(light(4, 3, 3)));
    drop(held);
    assert_eq!(tile.expect("fetched anyway").rgba[0], 1);
    assert!(log.contains("can't be deleted"), "{log}");
    assert!(log.contains("can't be kept at"), "{log}");
}

/// The cache under test's age rule: a day.
fn day_cache() -> crate::cache::TileCache {
    crate::cache::TileCache {
        dir: std::path::PathBuf::from("tiles"),
        max_age: Duration::from_secs(86_400),
    }
}

#[test]
fn unit_a_tile_younger_than_the_limit_is_fresh_and_an_older_one_is_not() {
    let cache = day_cache();
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let path = std::path::Path::new("tiles/4/3/3.tile");
    assert!(cache.is_young(path, Ok(now - Duration::from_secs(86_399)), now));
    assert!(!cache.is_young(path, Ok(now - Duration::from_secs(86_400)), now));
}

#[test]
fn unit_a_tile_whose_age_cant_be_read_is_old_and_logged() {
    let cache = day_cache();
    let path = std::path::Path::new("tiles/4/3/3.tile");
    let missing = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "no access");
    let (young, log) = logs_at(tracing::Level::WARN, || {
        cache.is_young(path, Err(missing), SystemTime::now())
    });
    assert!(!young);
    assert!(log.contains("has no readable age"), "{log}");
    assert!(log.contains("no access"), "{log}");
}

#[test]
fn unit_a_tile_written_in_the_future_counts_as_new_and_is_logged() {
    let cache = day_cache();
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let path = std::path::Path::new("tiles/4/3/3.tile");
    let (young, log) = logs_at(tracing::Level::WARN, || {
        cache.is_young(path, Ok(now + Duration::from_secs(60)), now)
    });
    assert!(young);
    assert!(log.contains("in the future"), "{log}");
}
