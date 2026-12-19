/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.081223
+ Revised: 	2026/12/16 03:56:13.422885
*/

//! Which store events a player's automatic entry rule matches, and which matches are armed.

use crate::auto_entry_rules::{all_days, clashes, pick, rule_matches, specificity};
use crate::{AutoEntryRule, Match, RuleScope};
use bounty_board_settings::StoreEventSettings;
use bounty_board_stores::StoreEvent;
use bounty_board_stores::testing::{in_madrid, store_event};
use jiff::civil::DateTime;
use jiff::{SignedDuration, ZonedDateTime};
use std::collections::BTreeSet;

const TOURNAMENT: &str = "[November 2026] OP Store Tournament Event";
const CHAMPIONSHIP: &str = "CS26-27 Store Championship October (Season 2) [EU]";

fn monday() -> ZonedDateTime {
    in_madrid(DateTime::constant(2026, 11, 23, 19, 0, 0, 0))
}

fn tuesday() -> ZonedDateTime {
    monday()
        .checked_add(SignedDuration::from_hours(24))
        .expect("in range")
}

fn stores() -> StoreEventSettings {
    StoreEventSettings {
        alert_radius_km: 10,
        favourite_stores: vec![30],
        ..StoreEventSettings::default()
    }
}

fn kinds(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn rule() -> AutoEntryRule {
    AutoEntryRule {
        scope: RuleScope::Store,
        store_id: Some(7),
        kinds: kinds(&["Store Tournament"]),
        ..AutoEntryRule::new(1)
    }
}

fn event_at(starts_at: ZonedDateTime, series: &str, store_id: i64, event_id: i64) -> StoreEvent {
    StoreEvent {
        store_id,
        starts_at,
        series: series.to_owned(),
        ..store_event(event_id)
    }
}

fn event() -> StoreEvent {
    event_at(monday(), TOURNAMENT, 7, 1)
}

fn later(by: SignedDuration) -> ZonedDateTime {
    monday().checked_add(by).expect("in range")
}

#[test]
fn test_a_store_rule_matches_only_that_store() {
    assert!(rule_matches(&rule(), &event(), &stores(), Some(50.0)));
    assert!(!rule_matches(
        &rule(),
        &event_at(monday(), TOURNAMENT, 8, 1),
        &stores(),
        Some(1.0)
    ));
}

#[test]
fn test_a_favourites_rule_matches_favourite_stores_at_any_distance() {
    let rule = AutoEntryRule {
        scope: RuleScope::Favourites,
        store_id: None,
        ..rule()
    };
    assert!(rule_matches(
        &rule,
        &event_at(monday(), TOURNAMENT, 30, 1),
        &stores(),
        Some(400.0)
    ));
    assert!(!rule_matches(&rule, &event(), &stores(), Some(1.0)));
}

#[test]
fn test_a_radius_rule_uses_the_alert_radius() {
    let rule = AutoEntryRule {
        scope: RuleScope::Radius,
        store_id: None,
        ..rule()
    };
    assert!(rule_matches(&rule, &event(), &stores(), Some(9.9)));
    assert!(!rule_matches(&rule, &event(), &stores(), Some(10.1)));
    assert!(!rule_matches(&rule, &event(), &stores(), None));
}

#[test]
fn test_a_monday_rule_matches_monday_and_not_tuesday() {
    let rule = AutoEntryRule {
        weekdays: BTreeSet::from([0]),
        ..rule()
    };
    assert!(rule_matches(&rule, &event(), &stores(), Some(1.0)));
    assert!(!rule_matches(
        &rule,
        &event_at(tuesday(), TOURNAMENT, 7, 1),
        &stores(),
        Some(1.0)
    ));
}

/// 23:30 on a Monday in Madrid is already Tuesday in Tokyo; the rule still sees a Monday (the store's own day,
/// whatever the PC's zone: the event carries its store's zone).
/// Set in the copy of this test that runs with the PC's zone in Tokyo.
const IN_TOKYO: &str = "BOUNTY_BOARD_TEST_IN_TOKYO";

/// 23:30 on a Monday in Madrid is already Tuesday in Tokyo; the rule still sees a Monday. Python set the process's
/// zone to Tokyo (`TZ`): so does this test, in a copy of the test binary run with `TZ=Asia/Tokyo`.
#[test]
fn test_the_weekday_is_the_store_s_own_whatever_the_pc_s_zone() {
    let late = in_madrid(DateTime::constant(2026, 11, 23, 23, 30, 0, 0));
    let tokyo = late.with_time_zone(jiff::tz::TimeZone::get("Asia/Tokyo").expect("Tokyo"));
    assert_eq!(tokyo.weekday(), jiff::civil::Weekday::Tuesday);
    let rule = AutoEntryRule {
        weekdays: BTreeSet::from([0]),
        ..rule()
    };
    if std::env::var_os(IN_TOKYO).is_some() {
        assert_eq!(jiff::tz::TimeZone::system().iana_name(), Some("Asia/Tokyo"));
    } else {
        in_tokyo("tests::domain_rules::test_the_weekday_is_the_store_s_own_whatever_the_pc_s_zone");
    }
    assert!(rule_matches(
        &rule,
        &event_at(late, TOURNAMENT, 7, 1),
        &stores(),
        Some(1.0)
    ));
}

/// Runs the test `name` of this binary again, alone, with the PC's zone in Tokyo; it must pass.
fn in_tokyo(name: &str) {
    let ran = std::process::Command::new(std::env::current_exe().expect("the test binary"))
        .args([name, "--exact", "--test-threads=1"])
        .env("TZ", "Asia/Tokyo")
        .env(IN_TOKYO, "1")
        .output()
        .expect("the test binary runs");
    let said = String::from_utf8_lossy(&ran.stdout);
    assert!(ran.status.success() && said.contains("1 passed"), "{said}");
}

#[test]
fn test_the_type_must_be_ticked() {
    let rule = AutoEntryRule {
        kinds: kinds(&["Pre-release"]),
        ..rule()
    };
    assert!(!rule_matches(&rule, &event(), &stores(), Some(1.0)));
}

#[test]
fn test_a_new_season_of_a_type_matches_the_same_rule() {
    let rule = AutoEntryRule {
        kinds: kinds(&["Store Championship"]),
        ..rule()
    };
    assert!(rule_matches(
        &rule,
        &event_at(monday(), CHAMPIONSHIP, 7, 1),
        &stores(),
        Some(1.0)
    ));
    let next = "CS27-28 Store Championship February (Season 3) [EU]";
    assert!(rule_matches(
        &rule,
        &event_at(monday(), next, 7, 1),
        &stores(),
        Some(1.0)
    ));
}

#[test]
fn test_an_unknown_kind_matches_only_with_other_ticked() {
    let instant = event_at(monday(), "Instant Event", 7, 1);
    assert!(!rule_matches(&rule(), &instant, &stores(), Some(1.0)));
    let other = AutoEntryRule {
        kinds: kinds(&["Other"]),
        ..rule()
    };
    assert!(rule_matches(&other, &instant, &stores(), Some(1.0)));
}

#[test]
fn test_a_rule_missing_a_day_a_type_or_its_store_matches_nothing() {
    for rule in [
        AutoEntryRule {
            weekdays: BTreeSet::new(),
            ..rule()
        },
        AutoEntryRule {
            kinds: BTreeSet::new(),
            ..rule()
        },
        AutoEntryRule {
            store_id: None,
            ..rule()
        },
    ] {
        assert!(
            !rule.ready() && !rule_matches(&rule, &event(), &stores(), Some(1.0)),
            "{rule:?}"
        );
    }
}

#[test]
fn test_a_new_rule_is_every_day_and_no_type_yet() {
    let rule = AutoEntryRule::new(1);
    assert!(rule.weekdays == all_days() && rule.kinds.is_empty() && !rule.ready());
}

#[test]
fn test_clashes_within_two_hours_inclusive() {
    let e = event();
    let other = |by| event_at(later(by), TOURNAMENT, 7, 2);
    assert!(clashes(&e, &[other(SignedDuration::from_mins(119))]));
    assert!(clashes(&e, &[other(SignedDuration::from_hours(2))]));
    assert!(!clashes(&e, &[other(SignedDuration::from_mins(121))]));
    // itself
    assert!(!clashes(&e, std::slice::from_ref(&e)));
}

#[test]
fn test_specificity_store_then_favourites_then_radius() {
    let ranks: Vec<u8> = RuleScope::ALL
        .iter()
        .map(|scope| {
            let store_id = (*scope == RuleScope::Store).then_some(7);
            specificity(&AutoEntryRule {
                scope: *scope,
                store_id,
                ..rule()
            })
        })
        .collect();
    let mut sorted = ranks.clone();
    sorted.sort_unstable();
    assert_eq!(ranks, sorted);
    assert_eq!(ranks.iter().collect::<BTreeSet<_>>().len(), 3);
}

#[test]
fn test_pick_keeps_the_more_specific_then_the_earlier_and_skips_clashes() {
    let habit = event_at(monday(), TOURNAMENT, 7, 1);
    let nearby = event_at(later(SignedDuration::from_hours(1)), TOURNAMENT, 8, 2);
    let next = event_at(later(SignedDuration::from_hours(5)), TOURNAMENT, 8, 3);
    let chosen = pick(
        vec![
            Match {
                event: nearby,
                rank: 2,
            },
            Match {
                event: habit.clone(),
                rank: 0,
            },
            Match {
                event: next.clone(),
                rank: 2,
            },
        ],
        &[],
    );
    assert_eq!(chosen, [habit, next]);
}

#[test]
fn test_pick_leaves_out_what_clashes_with_an_entry_already_taken() {
    let taken = event_at(monday(), TOURNAMENT, 7, 9);
    let soon = event_at(later(SignedDuration::from_mins(30)), TOURNAMENT, 7, 1);
    assert!(
        pick(
            vec![Match {
                event: soon,
                rank: 0
            }],
            &[taken]
        )
        .is_empty()
    );
}
