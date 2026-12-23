/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:18.852180
+ Revised: 	2026/12/15 20:57:15.566454
*/

//! `tests/application/test_alert_policy.py`: which gone events alert (ended ones follow the ended switch, the
//! rest the removals switch), and changes only while their switch is on.

use crate::alert::Alert;
use crate::policy::{AlertPolicy, MismatchedIds, TournamentRead};
use crate::text::AlertText;
use bounty_board_core::diff::{Diff, StoredPage, StoredRegional, diff_pages, diff_regionals};
use bounty_board_core::events::{EventPage, Regional};
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::testing::{REG_URL, page, regional};
use bounty_board_settings::Settings;
use jiff::civil::{Date, date};
use std::collections::BTreeMap;

/// After the fake regional's November 28-29 and the ended page's period.
const AFTER: Date = date(2026, 12, 1);
const BEFORE: Date = date(2026, 11, 1);

fn titled(title: &str, period: &str) -> EventPage {
    EventPage {
        title: title.to_owned(),
        period: period.to_owned(),
        ..page(REG_URL)
    }
}

fn ended_page() -> EventPage {
    titled("Extra Grand Battle", "September 25 - October 11, 2026")
}

fn open_page() -> EventPage {
    titled("Treasure Cup", "December 2026 onwards")
}

/// The removal and ended-event switches of a case.
#[derive(Clone, Copy)]
struct Switches {
    removals: bool,
    ended: bool,
}

/// The settings with the removal and ended-event switches as given.
fn settings(Switches { removals, ended }: Switches) -> Settings {
    let mut s = Settings::default();
    s.alerts.removals = removals;
    s.alerts.ended = ended;
    s
}

fn policy(settings: &Settings, today: Date) -> AlertPolicy<'_> {
    AlertPolicy {
        settings,
        today,
        text: AlertText::shared(),
    }
}

fn headlines(alerts: &[Alert]) -> Vec<String> {
    alerts.iter().map(|a| a.headline.clone()).collect()
}

fn gone_pages_on(s: &Settings, today: Date, pages: &[EventPage]) -> Vec<String> {
    let previous: BTreeMap<String, EventPage> = pages
        .iter()
        .enumerate()
        .map(|(i, p)| (format!("https://p.test/{i}"), p.clone()))
        .collect();
    let diff = Diff {
        removed: previous.keys().cloned().collect(),
        ..Diff::default()
    };
    headlines(&policy(s, today).page_alerts(&diff, &previous, &BTreeMap::new()))
}

fn gone_pages(s: &Settings, pages: &[EventPage]) -> Vec<String> {
    gone_pages_on(s, AFTER, pages)
}

fn gone_regional(s: &Settings, today: Date) -> Vec<String> {
    let diff = Diff {
        removed: vec![7],
        ..Diff::default()
    };
    let previous = BTreeMap::from([(7, regional())]);
    let read = TournamentRead {
        diff: &diff,
        new_ids: &[],
        previous: &previous,
    };
    headlines(&policy(s, today).regional_alerts(&read, "Regional").unwrap())
}

#[test]
fn test_ended_switch_is_off_by_default() {
    assert!(!Settings::default().alerts.ended);
}

#[test]
fn test_page_switches() {
    let cases: [(bool, bool, &[&str]); 4] = [
        (true, false, &["REMOVED: Treasure Cup"]),
        (
            true,
            true,
            &["ENDED: Extra Grand Battle", "REMOVED: Treasure Cup"],
        ),
        (false, true, &["ENDED: Extra Grand Battle"]),
        (false, false, &[]),
    ];
    for (removals, ended, expected) in cases {
        let found = gone_pages(
            &settings(Switches { removals, ended }),
            &[ended_page(), open_page()],
        );
        assert_eq!(found, expected, "removals {removals}, ended {ended}");
    }
}

#[test]
fn test_regional_alerts_under_its_own_switch() {
    for (removals, ended, today, word) in [
        (true, false, BEFORE, "REMOVED"),
        (false, true, AFTER, "ENDED"),
    ] {
        let [headline] = gone_regional(&settings(Switches { removals, ended }), today)
            .try_into()
            .unwrap();
        assert!(
            headline.starts_with(&format!("REGIONAL {word}")),
            "{headline}"
        );
    }
}

#[test]
fn test_regional_silent_when_its_switch_is_off() {
    for (removals, ended, today) in [(true, false, AFTER), (false, true, BEFORE)] {
        assert!(gone_regional(&settings(Switches { removals, ended }), today).is_empty());
    }
}

#[test]
fn test_page_changes_alert_only_while_that_switch_is_on() {
    for changes_on in [true, false] {
        let mut s = settings(Switches {
            removals: true,
            ended: false,
        });
        s.alerts.changes = changes_on;
        let (before, after) = (
            titled("Regionals A", "October 2026"),
            titled("Regionals A", "November 2026"),
        );
        let stored = [StoredPage {
            page: before.clone(),
            removed: false,
        }];
        let diff = diff_pages(&stored, &[after]);
        let previous = BTreeMap::from([(before.url.clone(), before)]);
        let found = policy(&s, BEFORE).page_alerts(&diff, &previous, &BTreeMap::new());
        assert_eq!(!found.is_empty(), changes_on);
    }
}

#[test]
fn test_regional_changes_alert_only_while_that_switch_is_on() {
    for changes_on in [true, false] {
        let mut s = settings(Switches {
            removals: true,
            ended: false,
        });
        s.alerts.changes = changes_on;
        let after = Regional {
            date_text: "December 5-6, 2026".to_owned(),
            ..regional()
        };
        let stored = [StoredRegional {
            id: 7,
            regional: regional(),
            removed: false,
        }];
        let diff = diff_regionals(&stored, &[after]);
        let previous = BTreeMap::from([(7, regional())]);
        let read = TournamentRead {
            diff: &diff,
            new_ids: &[],
            previous: &previous,
        };
        let found = policy(&s, BEFORE)
            .regional_alerts(&read, "Regional")
            .unwrap();
        assert_eq!(!found.is_empty(), changes_on);
    }
}

#[test]
fn regression_gone_page_with_an_impossible_year_follows_the_removals_switch() {
    // `parse_period` raised ValueError on such years, which would have aborted the whole check.
    for period in ["Sep 0000", "December - January 0001"] {
        let bad = titled("Odd Cup", period);
        assert_eq!(
            gone_pages(
                &settings(Switches {
                    removals: true,
                    ended: false
                }),
                std::slice::from_ref(&bad)
            ),
            ["REMOVED: Odd Cup"]
        );
        assert!(
            gone_pages(
                &settings(Switches {
                    removals: false,
                    ended: true
                }),
                &[bad]
            )
            .is_empty()
        );
    }
}

#[test]
fn test_page_on_its_last_day_follows_the_removals_switch_not_the_ended_one() {
    let s = settings(Switches {
        removals: false,
        ended: true,
    });
    assert!(gone_pages_on(&s, date(2026, 10, 11), &[ended_page()]).is_empty());
    assert_eq!(
        gone_pages_on(&s, date(2026, 10, 12), &[ended_page()]).len(),
        1
    );
}

#[test]
fn unit_new_pages_alert_while_their_switch_is_on_and_the_filters_match() {
    let mut s = settings(Switches {
        removals: true,
        ended: false,
    });
    s.event_keywords = vec!["treasure".to_owned()];
    let diff = Diff {
        added: vec![open_page(), ended_page()],
        ..Diff::default()
    };
    let venues = BTreeMap::from([(REG_URL.to_owned(), vec!["IFA, Elx, Spain".to_owned()])]);
    let found = policy(&s, BEFORE).page_alerts(&diff, &BTreeMap::new(), &venues);
    assert_eq!(
        headlines(&found),
        ["NEW: Treasure Cup (December 2026 onwards) - Elx, Spain"]
    );
    s.alerts.new_events = false;
    assert!(
        policy(&s, BEFORE)
            .page_alerts(&diff, &BTreeMap::new(), &venues)
            .is_empty()
    );
}

#[test]
fn unit_new_tournaments_alert_while_their_switch_is_on_and_the_region_is_followed() {
    let mut s = settings(Switches {
        removals: true,
        ended: false,
    });
    let oceania = Regional {
        region: "Oceania".to_owned(),
        ..regional()
    };
    let added = Diff {
        added: vec![regional(), oceania],
        ..Diff::default()
    };
    let read = TournamentRead {
        diff: &added,
        new_ids: &[3, 4],
        previous: &BTreeMap::new(),
    };
    let found = policy(&s, BEFORE)
        .regional_alerts(&read, "Regional")
        .unwrap();
    assert_eq!(
        found.iter().map(|a| a.regional_id).collect::<Vec<_>>(),
        [Some(3)]
    );
    s.alerts.new_regionals = false;
    assert!(
        policy(&s, BEFORE)
            .regional_alerts(&read, "Regional")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn regression_new_ids_that_dont_pair_with_the_new_tournaments_fail_loudly() {
    // Python's zip(strict=True) raised; a plain zip dropped the extra tournaments' alerts with no word.
    let mut s = Settings::default();
    let added = Diff {
        added: vec![regional(), regional()],
        ..Diff::default()
    };
    for ids in [&[3][..], &[3, 4, 5][..]] {
        let read = TournamentRead {
            diff: &added,
            new_ids: ids,
            previous: &BTreeMap::new(),
        };
        let (found, logged) = logs_at(tracing::Level::ERROR, || {
            policy(&s, BEFORE).regional_alerts(&read, "Regional")
        });
        let expected = MismatchedIds {
            ids: ids.len(),
            added: 2,
        };
        assert_eq!(found, Err(expected));
        assert!(logged.contains(&expected.to_string()), "{logged}");
    }
    s.alerts.new_regionals = false; // the new tournaments aren't paired with their IDs then, as in Python
    let read = TournamentRead {
        diff: &added,
        new_ids: &[],
        previous: &BTreeMap::new(),
    };
    assert_eq!(
        policy(&s, BEFORE).regional_alerts(&read, "Regional"),
        Ok(vec![])
    );
}

#[test]
fn unit_a_gone_key_never_stored_is_logged_and_skipped() {
    let diff: Diff<String, EventPage> = Diff {
        removed: vec!["https://p.test/ghost".to_owned()],
        ..Diff::default()
    };
    let s = settings(Switches {
        removals: true,
        ended: true,
    });
    let (found, logged) = bounty_board_core::log_capture::logs(|| {
        policy(&s, AFTER).page_alerts(&diff, &BTreeMap::new(), &BTreeMap::new())
    });
    assert!(found.is_empty() && logged.contains("ghost"), "{logged}");
}
