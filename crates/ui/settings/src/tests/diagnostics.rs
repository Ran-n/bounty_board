/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:47.454196
+ Revised: 	2026/12/20 15:58:47.454196
*/

//! Save diagnostics: the zip written in the background, and why it couldn't be (`test_settings_sections.py`,
//! `test_views.py`, `test_ui_fixes.py`). The dialog is in `rendered::system`.

use super::{
    made_up::{Answers, World, locked},
    shown::{Shown, act, show},
};
use bounty_board_core::log_capture::logs_at;
use bounty_board_ui_shared::messages::Kind;
use gpui::TestAppContext;
use std::{io, path::PathBuf};
use tracing::Level;

const BUG: &str = "Something went wrong inside the app. The details are in the log.";

fn save_to(shown: &mut Shown, target: PathBuf) {
    act!(shown, system, |system, cx| system
        .save_diagnostics(target, cx));
}

/// Where a test saves the zip, in the world's own folder.
fn target(shown: &Shown) -> PathBuf {
    shown.world.scratch.path().join("d.zip")
}

#[gpui::test]
fn test_diagnostics_without_a_button_are_saved_and_announced(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    let target = target(&shown);
    save_to(&mut shown, target.clone());
    let said = format!("Diagnostics saved to {}", target.display());
    assert_eq!(shown.message(), (Kind::Done, said));
    assert!(target.exists());
}

#[gpui::test]
fn test_the_diagnostics_zip_is_built_off_the_ui_with_the_button_dimmed(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    let target = target(&shown);
    shown.world.model.answer(Answers::Held);
    save_to(&mut shown, target.clone());
    assert_eq!(shown.told()["system"]["saving_diagnostics"], true);
    assert!(!target.exists());
    save_to(&mut shown, target.clone()); // a second click does nothing meanwhile
    shown.world.model.answer(Answers::AtOnce);
    shown.until("saved", |told| {
        told["system"]["saving_diagnostics"] == false
    });
    assert!(target.exists());
    assert!(shown.message().1.starts_with("Diagnostics saved to"));
    assert_eq!(shown.world.model.runs_of("bounty-board-diagnostics"), 1);
}

#[gpui::test]
fn test_diagnostics_that_cannot_be_written_without_a_button_are_logged_and_announced(
    cx: &mut TestAppContext,
) {
    let mut shown = show(World::new(), cx);
    *locked(&shown.world.model.zip_refused) = Some(io::ErrorKind::PermissionDenied);
    let target = target(&shown);
    let (said, log) = logs_at(Level::ERROR, || {
        save_to(&mut shown, target);
        shown.failure()
    });
    assert!(
        said.starts_with("Could not save the diagnostics:"),
        "{said}"
    );
    let logged = log.lines().find(|line| line.contains("d.zip"));
    assert!(logged.is_some_and(|line| line.contains("refused")), "{log}");
}

#[gpui::test]
fn test_save_diagnostics_failure_shows_and_logs(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    let missing = shown.world.scratch.path().join("missing").join("diag.zip");
    let (said, log) = logs_at(Level::ERROR, || {
        save_to(&mut shown, missing);
        shown.failure()
    });
    assert!(
        said.starts_with("Could not save the diagnostics:"),
        "{said}"
    );
    assert!(log.contains("saving the diagnostics"), "{log}");
}

fn a_bug_is_said_in_words(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    shown.world.model.answer(Answers::Panic);
    let target = target(&shown);
    save_to(&mut shown, target);
    assert_eq!(shown.failure(), BUG);
    assert_eq!(shown.told()["system"]["saving_diagnostics"], false);
}

#[gpui::test]
fn test_a_diagnostics_bug_is_said_in_words_and_frees_the_button(cx: &mut TestAppContext) {
    a_bug_is_said_in_words(cx);
}

/// In Rust there is always the button: the same as above.
#[gpui::test]
fn test_a_diagnostics_bug_without_a_button_is_said_in_words(cx: &mut TestAppContext) {
    a_bug_is_said_in_words(cx);
}
