/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:59:22.438849
+ Revised: 	2026/12/23 15:00:28.572555
*/

//! The Updates section: each state's words and buttons, checking, skipping and the switch (`test_updates_view.py`).
//! Installing is in [`installing`], cancelling its download in [`cancelling`], what the first start after an update
//! says in [`starting`].

mod cancelling;
mod installing;
mod starting;

use super::{
    made_up::{NEW, World, locked},
    shown::{Shown, act, show},
};
use bounty_board_core::{SourceError, log_capture::logs_at};
use bounty_board_update::testing::{Files, release, release_with};
use gpui::TestAppContext;
use jiff::ToSpan;
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};
use tracing::Level;

const BUG: &str = "Something went wrong inside the app. The details are in the log.";

/// A world where a check already found what the feed has.
fn checked(world: World) -> World {
    world.updates.check();
    world
}

/// What the section says and offers.
fn section(shown: &mut Shown) -> Value {
    shown.told()["updates"].clone()
}

fn result(shown: &mut Shown) -> (String, String) {
    let told = section(shown)["result"].clone();
    let text = |at: usize| told[at].as_str().unwrap_or_default().to_owned();
    (text(0), text(1))
}

fn buttons(shown: &mut Shown) -> Value {
    section(shown)["buttons"].clone()
}

fn said(text: &str, tone: &str) -> (String, String) {
    (text.to_owned(), tone.to_owned())
}

fn check_now(shown: &mut Shown) {
    act!(shown, updates, |updates, cx| updates.check_now(cx));
    shown.until("checked", |told| told["updates"]["checking"] == false);
}

fn skip(shown: &mut Shown, version: &str) {
    let section = shown.tab.read_with(shown.cx, |tab, _| tab.updates.clone());
    section.update(shown.cx, |updates, cx| updates.skip(version, cx));
    shown.cx.run_until_parked();
}

#[gpui::test]
fn test_before_any_check_it_says_so_and_offers_only_check_now(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    assert_eq!(section(&mut shown)["version"], "Version 0.16.1");
    assert_eq!(result(&mut shown), said("Not checked yet", "Quiet"));
    assert_eq!(buttons(&mut shown), json!(["Check now"]));
}

#[gpui::test]
fn test_up_to_date_names_the_version_and_when_it_was_checked(cx: &mut TestAppContext) {
    let world = World::new();
    world.feed.set(Ok(release("0.16.1")));
    let world = checked(world);
    world.clock.advance(2.hours());
    let mut shown = show(world, cx);
    let words = "Bounty Board 0.16.1 is up to date (checked 2 h ago)";
    assert_eq!(result(&mut shown), said(words, "Quiet"));
    assert_eq!(buttons(&mut shown), json!(["Check now"]));
}

#[gpui::test]
fn test_a_new_version_offers_release_notes_and_skip(cx: &mut TestAppContext) {
    let mut shown = show(checked(World::new()), cx);
    assert_eq!(result(&mut shown), said("Version 99.0.0 is out", "News"));
    let offered = json!(["Check now", "Release notes", "Skip this version"]);
    assert_eq!(buttons(&mut shown), offered);
}

/// A world where the new version was skipped.
fn skipped() -> World {
    let world = checked(World::new());
    world.change(|settings| NEW.clone_into(&mut settings.updates.skipped));
    world
}

#[gpui::test]
fn test_a_skipped_version_says_so_and_offers_dont_skip(cx: &mut TestAppContext) {
    let mut shown = show(skipped(), cx);
    let words = "Version 99.0.0 is out (skipped)";
    assert_eq!(result(&mut shown).0, words);
    let offered = json!(["Check now", "Release notes", "Don't skip"]);
    assert_eq!(buttons(&mut shown), offered);
}

#[gpui::test]
fn test_an_unsigned_new_version_says_no_build_yet_with_only_release_notes(cx: &mut TestAppContext) {
    let world = World::new().packaged();
    world.feed.set(Ok(release_with(NEW, Files::Unsigned)));
    let mut shown = show(checked(world), cx);
    let words = "Version 99.0.0 is out, but has no build for this system yet";
    assert_eq!(result(&mut shown), said(words, "Quiet"));
    assert_eq!(buttons(&mut shown), json!(["Check now", "Release notes"]));
    assert_eq!(section(&mut shown)["primary"], Value::Null);
}

#[gpui::test]
fn test_a_failed_check_says_why_in_words_in_the_danger_colour(cx: &mut TestAppContext) {
    let mut world = World::new();
    let failures = [
        (
            SourceError::Unreachable("x: ConnectError".to_owned()),
            "Couldn't reach GitHub / GitLab. Check the internet connection",
        ),
        (
            SourceError::Layout("x: unexpected answer".to_owned()),
            "GitHub / GitLab sent an answer the app doesn't understand",
        ),
    ];
    for (error, words) in failures {
        world.feed.set(Err(error));
        let mut shown = show(checked(world), cx);
        let (text, tone) = result(&mut shown);
        assert!(
            text.starts_with(&format!("Couldn't check for updates: {words}")),
            "{text}"
        );
        assert!(
            !text.contains("ConnectError") && !text.contains("x:"),
            "{text}"
        );
        assert_eq!(tone, "Wrong");
        world = shown.close();
    }
}

/// The check is held by the checker's own lock: another one is at it.
#[gpui::test]
fn test_while_a_check_runs_check_now_is_dimmed(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    let feed = shown.world.feed.clone();
    let held = locked(&feed.result);
    act!(shown, updates, |updates, cx| updates.check_now(cx));
    let words = "Checking for a new version…";
    assert_eq!(result(&mut shown), said(words, "Quiet"));
    assert_eq!(section(&mut shown)["checking"], true, "dimmed");
    act!(shown, updates, |updates, cx| updates.check_now(cx)); // nothing more is asked
    drop(held);
    shown.until("checked", |told| told["updates"]["checking"] == false);
    assert_eq!(result(&mut shown).0, "Version 99.0.0 is out");
    assert_eq!(feed.calls(), 1);
}

#[gpui::test]
fn test_check_now_works_with_the_switch_off(cx: &mut TestAppContext) {
    let world = World::new();
    world.change(|settings| settings.updates.check = false);
    let mut shown = show(world, cx);
    check_now(&mut shown);
    assert_eq!(shown.world.feed.calls(), 1);
    assert_eq!(result(&mut shown).0, "Version 99.0.0 is out");
}

/// What the header's notice said each time it was told of something.
fn told_to_the_header(shown: &mut Shown) -> Rc<RefCell<Vec<Option<String>>>> {
    let told = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&told);
    shown.cx.update(|_, cx| {
        let hear = move |updates: gpui::Entity<crate::UpdateActions>, cx: &mut gpui::App| {
            let notice = updates.read(cx).header();
            heard.borrow_mut().push(notice.map(|notice| notice.label));
        };
        cx.observe(&shown.updates, hear).detach();
    });
    told
}

#[gpui::test]
fn test_check_now_tells_the_header(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    let told = told_to_the_header(&mut shown);
    check_now(&mut shown);
    let last = told.borrow().last().cloned().flatten();
    assert_eq!(last.as_deref(), Some("Install 99.0.0"));
}

/// The feed itself fails: a check keeps what the feeds answer in its status, so only a bug gets this far.
#[gpui::test]
fn test_a_bug_in_check_now_is_shown_in_words_and_the_button_works_again(cx: &mut TestAppContext) {
    let mut world = World::new();
    world.break_the_feed();
    let mut shown = show(world, cx);
    check_now(&mut shown);
    assert_eq!(shown.failure(), BUG);
    assert_eq!(section(&mut shown)["checking"], false);
}

#[gpui::test]
fn test_skip_saves_the_version_and_hides_the_offer(cx: &mut TestAppContext) {
    let mut shown = show(checked(World::new()), cx);
    let told = told_to_the_header(&mut shown);
    skip(&mut shown, NEW);
    assert_eq!(shown.world.current().updates.skipped, NEW);
    assert!(shown.world.updates.status().offered.is_none());
    assert_eq!(buttons(&mut shown)[2], "Don't skip");
    assert_eq!(*told.borrow(), [None], "the header shows nothing now");
}

#[gpui::test]
fn test_dont_skip_clears_the_setting_and_offers_it_again(cx: &mut TestAppContext) {
    let mut shown = show(skipped(), cx);
    skip(&mut shown, "");
    assert_eq!(shown.world.current().updates.skipped, "");
    assert_eq!(result(&mut shown).0, "Version 99.0.0 is out");
}

#[gpui::test]
fn test_a_skip_that_cant_be_saved_says_so_and_keeps_the_offer(cx: &mut TestAppContext) {
    let mut shown = show(checked(World::new()), cx);
    shown.world.refuse_saves();
    let ((), log) = logs_at(Level::ERROR, || skip(&mut shown, NEW));
    assert!(shown.world.updates.status().offered.is_some());
    assert_eq!(buttons(&mut shown)[2], "Skip this version");
    let why = shown.failure();
    assert!(
        why.contains("the settings file was locked at start-up"),
        "{why}"
    );
    assert!(log.contains("could not save the settings"), "{log}");
}

#[gpui::test]
fn test_a_dont_skip_that_cant_be_saved_keeps_the_skip(cx: &mut TestAppContext) {
    let mut shown = show(skipped(), cx);
    shown.world.refuse_saves();
    skip(&mut shown, "");
    assert_eq!(shown.world.current().updates.skipped, NEW);
    assert_eq!(buttons(&mut shown)[2], "Don't skip");
}

#[gpui::test]
fn test_the_switch_saves_the_setting(cx: &mut TestAppContext) {
    let shown = show(World::new(), cx);
    let label = bounty_board_i18n::t("settings.updates.check");
    assert_eq!(label, "Check for new versions");
    assert!(shown.world.current().updates.check);
    act!(shown, updates, |updates, cx| updates.switch(&false, cx));
    assert!(!shown.world.current().updates.check);
}
