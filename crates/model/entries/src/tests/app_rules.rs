/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.881517
+ Revised: 	2026/12/16 03:56:13.222125
*/

//! The players' automatic entry rules: which listed events they arm, asking TCG+ as little as it can.

use super::rules_setup::{Setup, events, habit_kinds, opens};
use crate::{
    AutoEntryRule, EntryConditions, Question, QuestionKind, Questionnaire, RETRY_AFTER,
    RULES_QUIET, RuleScope,
};
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use jiff::{SignedDuration, Span};
use std::collections::BTreeSet;
use std::sync::Arc;

#[test]
fn test_a_monday_habit_arms_the_monday_events_of_that_store_only() {
    let setup = Setup::new();
    setup.habit(&[0]);
    assert_eq!(setup.rules.apply().unwrap(), 2);
    // both Mondays at Dragon Cards; not Wednesday's, not Hobby Port's
    assert_eq!(setup.armed(), BTreeSet::from([1, 4]));
}

#[test]
fn test_a_second_pass_arms_nothing_new_and_asks_tcg_plus_nothing() {
    let setup = Setup::new();
    setup.habit(&[0]);
    setup.rules.apply().unwrap();
    setup.wired.api.with(|s| s.reads.clear());
    assert_eq!(setup.rules.apply().unwrap(), 0);
    assert!(setup.reads().is_empty());
}

#[test]
fn test_a_hand_disarm_is_never_rearmed_and_the_next_week_still_is() {
    let setup = Setup::new();
    setup.habit(&[0]);
    setup.rules.apply().unwrap();
    setup.auto.disarm(setup.ran, 1).unwrap();
    setup.rules.apply().unwrap();
    assert_eq!(setup.armed(), BTreeSet::from([4]));
}

#[test]
fn test_a_signed_out_player_gets_nothing_and_keeps_the_rules() {
    let setup = Setup::new();
    setup.habit(&[0]);
    setup.wired.entries.sign_out(setup.ran).unwrap();
    assert_eq!(setup.rules.apply().unwrap(), 0);
    assert!(setup.armed().is_empty());
    assert_eq!(setup.rules.all().unwrap().len(), 1);
}

#[test]
fn test_an_event_refusing_arming_is_asked_once() {
    let setup = Setup::new();
    let asks = Questionnaire::new(
        vec![Question::new(1, QuestionKind::Text, "Deck?").required()],
        "",
    );
    let asking = EntryConditions {
        questionnaire: asks,
        ..EntryConditions::opening(opens())
    };
    setup.wired.api.with(|s| s.conditions_for.insert(1, asking));
    setup.habit(&[0]);
    let (_, logged) = logs_at(tracing::Level::INFO, || {
        setup.rules.apply().unwrap();
        setup.wired.api.with(|s| s.reads.clear());
        setup.rules.apply().unwrap();
    });
    assert_eq!(setup.armed(), BTreeSet::from([4]));
    assert!(
        !setup
            .reads()
            .contains(&("conditions".to_owned(), "Ran".to_owned(), 1))
    );
    assert_eq!(
        logged.matches("matches a rule but can't be armed").count(),
        1,
        "{logged}"
    );
}

#[test]
fn test_tcg_plus_down_is_tried_again_only_later() {
    let setup = Setup::new();
    setup.habit(&[0]);
    setup
        .wired
        .api
        .with(|s| s.down = Some(SourceError::Unreachable("unreachable".to_owned())));
    assert_eq!(setup.rules.apply().unwrap(), 0);
    setup.wired.api.with(|s| s.down = None);
    // not yet
    assert_eq!(setup.rules.apply().unwrap(), 0);
    setup
        .wired
        .clock
        .advance(Span::try_from(RETRY_AFTER).unwrap());
    assert_eq!(setup.rules.apply().unwrap(), 2);
}

#[test]
fn test_a_clash_keeps_the_more_specific_rule_s_event() {
    let setup = Setup::new();
    setup.habit(&[0]);
    let favourites = AutoEntryRule {
        kinds: BTreeSet::from(["Store Tournament".to_owned(), "Other".to_owned()]),
        position: 1,
        ..AutoEntryRule::new(setup.ran)
    };
    setup.rules.save(&favourites).unwrap();
    setup.rules.apply().unwrap();
    // Hobby Port's starts an hour after the habit's
    let armed = setup.armed();
    assert!(armed.contains(&1) && !armed.contains(&3), "{armed:?}");
}

#[test]
fn test_an_entered_event_blocks_a_clashing_match() {
    let setup = Setup::new();
    setup
        .wired
        .api
        .with(|s| s.entries.insert("bnid-1".to_owned(), BTreeSet::from([3])));
    setup.wired.entries.refresh(None);
    setup.habit(&[0]);
    setup.rules.apply().unwrap();
    assert_eq!(setup.armed(), BTreeSet::from([4]));
}

#[test]
fn test_events_whose_registration_opened_are_left_alone() {
    let setup = Setup::new();
    setup.habit(&[0]);
    setup.wired.clock.advance(Span::new().hours(3));
    assert_eq!(setup.rules.apply().unwrap(), 0);
}

#[test]
fn test_a_rule_with_no_type_arms_nothing() {
    let setup = Setup::new();
    setup.rules.add(setup.ran).unwrap();
    assert_eq!(setup.rules.apply().unwrap(), 0);
}

#[test]
fn test_add_habit_makes_a_store_rule_then_ticks_more_days() {
    let setup = Setup::new();
    let [first, second, ..] = events();
    setup.rules.add_habit(setup.ran, &first).unwrap();
    setup.rules.add_habit(setup.ran, &second).unwrap();
    let all = setup.rules.all().unwrap();
    assert_eq!(all.len(), 1);
    let rule = &all[0];
    assert!(rule.scope == RuleScope::Store && rule.store_id == Some(7));
    assert!(rule.weekdays == BTreeSet::from([0, 2]) && rule.kinds == habit_kinds());
    assert_eq!(*setup.changed.lock().unwrap(), [true, true]);
}

#[test]
fn test_editing_tells_the_timer() {
    let setup = Setup::new();
    let rule = setup.rules.add(setup.ran).unwrap();
    // an empty rule arms nothing
    assert!(setup.changed.lock().unwrap().is_empty());
    let edited = AutoEntryRule {
        kinds: habit_kinds(),
        id: rule.id,
        ..AutoEntryRule::new(setup.ran)
    };
    setup.rules.save(&edited).unwrap();
    setup.rules.delete(rule.id.unwrap()).unwrap();
    assert_eq!(*setup.changed.lock().unwrap(), [true, true]);
    assert!(setup.rules.all().unwrap().is_empty());
}

#[test]
fn test_the_timer_applies_the_rules_unless_an_opening_is_close() {
    let setup = Setup::new();
    let rules = Arc::clone(&setup.rules);
    setup.auto.follow_rules(Box::new(move || rules.apply()));
    setup.habit(&[0]);
    setup.auto.apply_rules();
    assert_eq!(setup.armed(), BTreeSet::from([1, 4]));
    // plans the warm-up, an hour and a half away
    setup.auto.tick().unwrap();
    let wednesday = AutoEntryRule {
        scope: RuleScope::Store,
        store_id: Some(7),
        weekdays: BTreeSet::from([2]),
        kinds: habit_kinds(),
        position: 1,
        ..AutoEntryRule::new(setup.ran)
    };
    setup.rules.save(&wednesday).unwrap();
    setup.auto.rules_due();
    let now = setup.wired.clock_now();
    let close = opens().duration_since(now) - RULES_QUIET + SignedDuration::from_secs(60);
    setup.wired.clock.advance(Span::try_from(close).unwrap());
    setup.auto.tick().unwrap();
    setup.auto.apply_rules();
    // too close to the opening: waits
    assert!(!setup.armed().contains(&2));
}
