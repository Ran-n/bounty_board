/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:59:24.935421
+ Revised: 	2026/12/24 19:21:29.046318
*/

//! What the app says of an update at its first start after one, and that what it reads of it is read off the window's
//! thread.

use crate::tests::{
    made_up::World,
    shown::{Shown, show},
};
use bounty_board_ui_shared::messages::Kind;
use gpui::TestAppContext;
use std::{
    io,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};
use tracing::Level;
use tracing_subscriber::fmt::MakeWriter;

/// Where the lines of a test's log go.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl Lines {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap_or_else(PoisonError::into_inner)).into_owned()
    }
}

impl io::Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl MakeWriter<'_> for Lines {
    type Writer = Self;

    fn make_writer(&self) -> Self::Writer {
        self.clone()
    }
}

/// Something an earlier update left, which the start deletes.
fn with_leftovers(world: World) -> World {
    let left = world.scratch.path().join("bounty-board.exe.old");
    std::fs::write(&left, b"MZ old").expect("a leftover");
    *super::locked(&world.installer.left) = Some(left);
    world
}

fn start(shown: &mut Shown, updated_from: Option<&str>) {
    let updates = shown.updates.clone();
    updates.update(shown.cx, |updates, cx| {
        updates.announce_update(updated_from, cx);
    });
}

fn until_cleaned(shown: &mut Shown) {
    let left = shown.world.scratch.path().join("bounty-board.exe.old");
    shown.until("cleaned up", |_| !left.exists());
}

#[gpui::test]
fn test_the_first_start_after_an_update_says_so_once(cx: &mut TestAppContext) {
    let mut shown = show(with_leftovers(World::new()), cx);
    start(&mut shown, Some("0.16.0"));
    let said = (Kind::Done, "Updated to 0.16.1".to_owned());
    assert_eq!(shown.message(), said);
    until_cleaned(&mut shown);
    assert_eq!(shown.messages(), [said]);
}

#[gpui::test]
fn test_the_first_start_after_an_update_for_all_users_says_so_too(cx: &mut TestAppContext) {
    let world = with_leftovers(World::new());
    let updates = world.scratch.path().join("updates");
    std::fs::create_dir_all(&updates).expect("the updates' folder");
    let note = updates.join(bounty_board_update::install::SETUP_NOTE);
    let said = r#"{"version": "0.16.1", "from": "0.16.0", "all_users": true}"#;
    std::fs::write(&note, said).expect("the note its setup leaves");
    let mut shown = show(world, cx);
    start(&mut shown, None);
    let said = (Kind::Done, "Updated to 0.16.1".to_owned());
    assert_eq!(shown.message(), said);
    until_cleaned(&mut shown);
    assert_eq!(shown.messages(), [said]);
    assert!(!note.exists());
}

/// What the 0.x helper wrote of a failed update, where it writes it.
fn with_a_failed_update(world: &World) -> PathBuf {
    let updates = world.scratch.path().join("updates");
    std::fs::create_dir_all(&updates).expect("the updates' folder");
    let result = updates.join("result.json");
    let failed = r#"{"ok": false, "version": "0.17.0", "problem": "busy", "detail": "in use"}"#;
    std::fs::write(&result, failed).expect("what the old helper wrote");
    result
}

#[gpui::test]
fn test_a_start_after_a_failed_update_says_why(cx: &mut TestAppContext) {
    let world = World::new();
    let result = with_a_failed_update(&world);
    let mut shown = show(world, cx);
    start(&mut shown, None);
    let said = shown.failure();
    let why = "The update to 0.17.0 failed: the app folder was in use";
    assert!(said.starts_with(why), "{said}");
    assert!(!result.exists());
}

/// The record of a failed update is a file: read, and deleted, on a thread of its own, never on the window's.
#[gpui::test]
fn regression_the_last_update_is_read_off_the_windows_thread(cx: &mut TestAppContext) {
    let world = World::new();
    with_a_failed_update(&world);
    let mut shown = show(world, cx);
    let lines = Lines::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(lines.clone())
        .with_thread_names(true)
        .with_ansi(false)
        .with_max_level(Level::WARN)
        .finish();
    tracing::subscriber::with_default(subscriber, || start(&mut shown, None));
    shown.failure();
    let logged = lines.text();
    let read = logged
        .lines()
        .find(|line| line.contains("the last update, to 0.17.0, failed"));
    let read = read.unwrap_or_else(|| panic!("the record read: {logged}"));
    assert!(read.contains(" bounty-board-update-result "), "{read}");
}

/// After an update that worked, what an earlier one recorded of its failure is deleted, and not told.
#[gpui::test]
fn unit_a_start_after_an_update_deletes_an_older_failure_unsaid(cx: &mut TestAppContext) {
    let world = with_leftovers(World::new());
    let result = with_a_failed_update(&world);
    let mut shown = show(world, cx);
    start(&mut shown, Some("0.16.0"));
    until_cleaned(&mut shown);
    shown.until("the record deleted", |_| !result.exists());
    let said = (Kind::Done, "Updated to 0.16.1".to_owned());
    assert_eq!(shown.messages(), [said]);
}

#[gpui::test]
fn test_an_ordinary_start_says_nothing_but_still_cleans_up(cx: &mut TestAppContext) {
    let mut shown = show(with_leftovers(World::new()), cx);
    start(&mut shown, None);
    until_cleaned(&mut shown);
    assert!(shown.messages().is_empty());
}

/// What an installed copy writes before its setup runs; still there at the next start, the setup stopped part-way.
fn with_an_unfinished_setup(world: &World) -> PathBuf {
    let updates = world.scratch.path().join("updates");
    std::fs::create_dir_all(&updates).expect("the updates' folder");
    std::fs::write(updates.join("setup.log"), "Error: in use\n").expect("its log");
    let note = updates.join("setup-note.json");
    std::fs::write(&note, r#"{"version": "0.17.0", "from": "0.16.1"}"#).expect("the note");
    note
}

/// The setup opens the app again whether it finished or not: one that stopped part-way is told, naming its log,
/// and the app doesn't claim it was updated.
#[gpui::test]
fn test_a_setup_that_stopped_part_way_is_told_instead_of_the_update(cx: &mut TestAppContext) {
    let world = World::new();
    let note = with_an_unfinished_setup(&world);
    let log = note.with_file_name("setup.log");
    let mut shown = show(world, cx);
    start(&mut shown, Some("0.16.0"));
    let said = shown.failure();
    let why = "The update to 0.17.0 failed: the installer stopped before it finished. Its log is ";
    assert!(
        said.starts_with(why) && said.contains(&log.display().to_string()),
        "{said}"
    );
    assert!(!note.exists());
    assert_eq!(shown.messages().len(), 1, "no word of an update");
}
