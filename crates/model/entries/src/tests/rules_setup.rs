/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.106739
+ Revised: 	2026/12/16 04:26:14.392992
*/

//! The automatic entry rules' test setup: Ran signed in, four store events listed (Mondays 1 and 4 and Wednesday 2
//! at Dragon Cards, Monday 3 an hour later at the favourite Hobby Port), all opening two hours after the start.

use super::world::{Wired, ran_account};
use crate::testing::EntriesUow;
use crate::{
    AutoEntries, AutoEntryParts, AutoEntryRule, AutoEntryRules, EntryConditions, RuleParts,
    RuleScope,
};
use bounty_board_core::testing::start;
use bounty_board_settings::Settings;
use bounty_board_settings::testing::FakeSettings;
use bounty_board_stores::StoreEvent;
use bounty_board_stores::testing::{home, in_madrid, store_event};
use jiff::civil::DateTime;
use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

const TOURNAMENT: &str = "[October 2026] OP Store Tournament Event";

pub(super) fn opens() -> Timestamp {
    start()
        .checked_add(SignedDuration::from_hours(2))
        .expect("in range")
}

fn monday(by: SignedDuration) -> ZonedDateTime {
    in_madrid(DateTime::constant(2026, 10, 5, 19, 0, 0, 0))
        .checked_add(by)
        .expect("in range")
}

pub(super) fn events() -> [StoreEvent; 4] {
    let event = |id, store_id, starts_at| StoreEvent {
        store_id,
        starts_at,
        registration_opens_at: Some(opens()),
        series: TOURNAMENT.to_owned(),
        ..store_event(id)
    };
    let day = SignedDuration::from_hours(24);
    [
        event(1, 7, monday(SignedDuration::ZERO)),
        event(2, 7, monday(day * 2)),
        StoreEvent {
            store_name: "Hobby Port".to_owned(),
            ..event(3, 8, monday(SignedDuration::from_hours(1)))
        },
        event(4, 7, monday(day * 7)),
    ]
}

pub(super) fn habit_kinds() -> BTreeSet<String> {
    BTreeSet::from(["Store Tournament".to_owned()])
}

pub(super) struct Setup {
    pub wired: Wired,
    pub auto: Arc<AutoEntries<EntriesUow>>,
    pub rules: Arc<AutoEntryRules<EntriesUow>>,
    pub ran: i64,
    pub changed: Arc<Mutex<Vec<bool>>>,
}

impl Setup {
    pub(super) fn new() -> Self {
        let wired = Wired::new();
        wired.list(&events());
        let ran = wired.ran;
        wired.keep(ran, "token-1", &ran_account());
        wired.api.with(|s| {
            for event in events() {
                s.conditions_for
                    .insert(event.id, EntryConditions::opening(opens()));
            }
        });
        let parts = AutoEntryParts {
            entries: Arc::clone(&wired.entries),
            alerts: super::auto_world::dispatcher(&wired) as _,
            clock: Arc::new(wired.clock.clone()),
        };
        let auto = Arc::new(AutoEntries::new(wired.uow.clone(), parts).expect("the arms read"));
        let mut settings = Settings {
            home: home(),
            ..Settings::default()
        };
        settings.stores.favourite_stores = vec![8];
        let changed: Arc<Mutex<Vec<bool>>> = Arc::default();
        let (arming, told) = (Arc::clone(&auto), Arc::clone(&changed));
        let rules = AutoEntryRules::new(
            wired.uow.clone(),
            RuleParts {
                entries: Arc::clone(&wired.entries),
                arm: Arc::new(move |player, event| arming.arm(player, event)),
                changed: Arc::new(move || told.lock().unwrap().push(true)),
                settings: Arc::new(FakeSettings::new(settings)),
                clock: Arc::new(wired.clock.clone()),
            },
        );
        Self {
            wired,
            auto,
            rules: Arc::new(rules),
            ran,
            changed,
        }
    }

    pub(super) fn armed(&self) -> BTreeSet<i64> {
        events()
            .iter()
            .map(|e| e.id)
            .filter(|id| !self.auto.armed(*id).is_empty())
            .collect()
    }

    pub(super) fn habit(&self, days: &[u8]) -> AutoEntryRule {
        let rule = AutoEntryRule {
            scope: RuleScope::Store,
            store_id: Some(7),
            weekdays: days.iter().copied().collect(),
            kinds: habit_kinds(),
            ..AutoEntryRule::new(self.ran)
        };
        self.rules.save(&rule).unwrap()
    }

    pub(super) fn reads(&self) -> Vec<(String, String, i64)> {
        self.wired.api.with(|s| s.reads.clone())
    }
}
