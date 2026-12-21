/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:10.186117
+ Revised: 	2026/12/21 02:15:10.186117
*/

//! Saving tournaments as an `.ics` file: nothing dated, the save dialog dismissed, a file written (always with the
//! `.ics` extension, off the window's thread) and a folder that can't be written to. The ported cases of
//! `tests/ui/test_calendar_export.py`.

use super::made_up::{World, seeded};
use super::opened::{shown, tab};
use crate::TournamentsTab;
use bounty_board_check::RegionalView;
use bounty_board_core::log_capture::logs_at;
use gpui::{Entity, TestAppContext, VisualTestContext};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Exports `views` and answers the save dialog with `answer` (`None`: dismissed); then waits for the outcome.
fn export(
    tab: &Entity<TournamentsTab>,
    views: Vec<RegionalView>,
    answer: Option<PathBuf>,
    cx: &mut VisualTestContext,
) {
    tab.update(cx, |tab, cx| tab.export(views, cx));
    cx.run_until_parked();
    if cx.did_prompt_for_new_path() {
        cx.simulate_new_path_selection(|_| answer);
    }
    cx.run_until_parked();
}

/// Waits until a message is on screen.
fn told(cx: &mut VisualTestContext) -> Vec<String> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        cx.run_until_parked();
        let said = shown(cx);
        if !said.is_empty() {
            return said;
        }
        assert!(Instant::now() < deadline, "nothing was said");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn events_in(file: &Path) -> usize {
    fs::read_to_string(file)
        .expect("the calendar")
        .matches("BEGIN:VEVENT")
        .count()
}

#[gpui::test]
fn test_saves_the_dated_regionals_with_the_ics_extension(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().expect("a folder");
    let (tab, _, cx) = tab(&World::new(seeded()), cx);
    export(&tab, seeded(), Some(folder.path().join("mine.txt")), cx);
    assert_eq!(
        told(cx),
        ["Saved 3 events to mine.ics. Open it to add them to your calendar."]
    );
    assert_eq!(events_in(&folder.path().join("mine.ics")), 3);
}

/// iCalendar wants CRLF; a write that changed line ends must not double them.
#[gpui::test]
fn test_crlf_line_ends_are_kept(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().expect("a folder");
    let (tab, _, cx) = tab(&World::new(seeded()), cx);
    export(&tab, seeded(), Some(folder.path().join("c.ics")), cx);
    told(cx);
    let raw = fs::read(folder.path().join("c.ics")).expect("the calendar");
    let has = |needle: &[u8]| raw.windows(needle.len()).any(|window| window == needle);
    assert!(has(b"\r\n") && !has(b"\r\r\n"));
}

#[gpui::test]
fn test_nothing_dated_says_so_without_asking_where(cx: &mut TestAppContext) {
    let (tab, _, cx) = tab(&World::new(seeded()), cx);
    let undated = seeded()
        .into_iter()
        .map(|view| RegionalView { span: None, ..view });
    export(&tab, undated.collect(), None, cx);
    assert!(!cx.did_prompt_for_new_path());
    assert_eq!(
        told(cx),
        ["Nothing to export: no dated tournaments in this list."]
    );
}

#[gpui::test]
fn test_a_dismissed_dialog_writes_nothing(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    let (tab, _, cx) = tab(&world, cx);
    export(&tab, seeded(), None, cx);
    assert!(shown(cx).is_empty());
    assert!(
        world
            .data
            .calendars
            .lock()
            .expect("the calendars")
            .is_empty()
    );
}

/// The worker logs the failed write as a warning (its label names the file); the window says why.
#[gpui::test]
fn test_a_folder_that_cannot_be_written_shows_and_logs(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().expect("a folder");
    let (tab, _, cx) = tab(&World::new(seeded()), cx);
    let missing = folder.path().join("missing").join("r.ics");
    let (said, log) = logs_at(tracing::Level::WARN, || {
        export(&tab, seeded(), Some(missing), cx);
        told(cx)
    });
    assert!(said[0].starts_with("Could not save r.ics:"), "{said:?}");
    assert!(
        log.lines()
            .any(|line| line.contains("writing") && line.contains("failed")),
        "{log}"
    );
}

/// The calendar was built and written inside the window's own work, so a slow disk froze it until the write was done.
/// The write now waits in a worker; the window says it is saved once the worker is done.
#[gpui::test]
fn regression_the_file_is_written_off_the_ui_loop(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().expect("a folder");
    let world = World::new(seeded());
    let (tab, _, cx) = tab(&world, cx);
    let hold = world.data.hold();
    export(&tab, seeded(), Some(folder.path().join("later.txt")), cx);
    assert!(!folder.path().join("later.ics").exists() && shown(cx).is_empty());
    hold.set();
    assert_eq!(
        told(cx),
        ["Saved 3 events to later.ics. Open it to add them to your calendar."]
    );
    assert_eq!(events_in(&folder.path().join("later.ics")), 3);
}
