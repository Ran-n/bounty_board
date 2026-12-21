/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:37.741663
+ Revised: 	2026/12/20 15:29:37.741663
*/

//! "Enter ran here every Saturday", at the top of a store event's open details.

use super::{
    made_up::{RAN, World},
    shown::Shown,
};
use crate::{
    messages::Kind,
    tests::{told, until},
};
use bounty_board_core::{log_capture::logs_at, store::StoreError, testing::start};
use bounty_board_entries::RuleScope;
use gpui::TestAppContext;
use std::collections::BTreeSet;
use tracing::Level;

/// Clicks ran's button and waits for what it says.
fn add(shown: &mut Shown<'_>) {
    let before = shown.told().len();
    shown.press("habit-1-1");
    until(shown.cx, "the answer", |cx| told(cx).len() > before);
}

#[gpui::test]
fn test_the_store_shortcut_adds_a_weekly_rule(cx: &mut TestAppContext) {
    let mut shown = Shown::new(World::new(&[RAN]).with_pages(), cx);
    assert!(!shown.has("habit-1-1"), "in the open details only");
    shown.click("details-1");
    assert!(shown.has("habit-1-1") && !shown.has("habit-1-2"));
    add(&mut shown);
    let rules = shown.world.rules.all().expect("the rules");
    let [rule] = rules.as_slice() else {
        panic!("one rule: {rules:?}");
    };
    assert_eq!((rule.scope, rule.store_id), (RuleScope::Store, Some(7)));
    assert_eq!(rule.weekdays, BTreeSet::from([5]));
    let kinds = BTreeSet::from(["Store Tournament".to_owned()]);
    assert_eq!(rule.kinds, kinds);
    let (kind, message) = shown.told().pop().expect("a message");
    assert!(
        kind == Kind::Done && message.contains("Rule added for ran"),
        "{message}"
    );
}

#[gpui::test]
fn unit_a_weekly_rule_that_cannot_be_saved_is_told_and_logged(cx: &mut TestAppContext) {
    let mut shown = Shown::new(World::both().with_pages(), cx);
    shown.click("details-1");
    let full = StoreError::Failed("disk full".to_owned());
    shown.world.uow.fail_with(Some(full));
    let ((), log) = logs_at(Level::ERROR, || add(&mut shown));
    assert!(
        log.contains("weekly rule for player 1 at store 7") && log.contains("disk full"),
        "{log}"
    );
    assert_eq!(shown.told()[0].0, Kind::Failure);
    shown.world.uow.fail_with(None);
    add(&mut shown); // the button works again
    assert_eq!(shown.world.rules.all().expect("the rules").len(), 1);
}

#[gpui::test]
fn unit_an_event_the_store_no_longer_runs_offers_no_weekly_rule(cx: &mut TestAppContext) {
    let world = World::both().with_pages();
    world.change(|views| views[0].event.cancelled = true);
    let mut shown = Shown::new(world, cx);
    shown.click("details-1");
    assert!(!shown.has("habit-1-1"));
    shown.world.change(|views| {
        views[0].event.cancelled = false;
        views[0].removed_at = Some(start());
    });
    shown.refresh();
    assert!(!shown.has("habit-1-1"));
}
