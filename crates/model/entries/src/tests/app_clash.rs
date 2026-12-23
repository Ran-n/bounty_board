/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.781684
+ Revised: 	2026/12/16 03:56:13.123738
*/

//! Naming the entry a time clash is with: the closest of the player's entries within two hours.

use super::world::Wired;
use crate::{EntryOutcome, EntryResult};
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_stores::StoreEvent;
use bounty_board_stores::testing::{in_madrid, store_event};
use jiff::civil::{Date, Time};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

fn entries_of(events: &[i64]) -> BTreeMap<String, BTreeSet<i64>> {
    BTreeMap::from([("bnid-1".to_owned(), events.iter().copied().collect())])
}

fn clash() -> EntryResult {
    EntryResult::new(EntryOutcome::TimeClash)
}

/// Event `id` at store `store_id` (`name`), on 10 Oct 2026 at `time` in Madrid.
fn at_store(id: i64, store_id: i64, name: &str, time: Time) -> StoreEvent {
    StoreEvent {
        store_id,
        store_name: name.to_owned(),
        starts_at: in_madrid(Date::constant(2026, 10, 10).to_datetime(time)),
        ..store_event(id)
    }
}

#[test]
fn test_a_clash_names_the_entry_within_two_hours() {
    let w = Wired::signed_in();
    w.list(&[
        store_event(1),
        at_store(2, 20, "Hobby Port", Time::constant(18, 30, 0, 0)),
        at_store(3, 30, "Far Away", Time::constant(23, 0, 0, 0)),
    ]);
    w.api.with(|s| {
        s.answer = clash();
        s.entries = entries_of(&[2, 3]);
    });
    let found = w.entries.register(w.ran, 1, &[]).unwrap();
    assert_eq!(
        found,
        EntryResult::with_detail(EntryOutcome::TimeClash, "Hobby Port, Sat 10 Oct · 18:30")
    );
    assert_eq!(w.entries.entered(w.ran, 1), Some(false));
}

#[test]
fn test_a_clash_names_the_closest_of_several() {
    let w = Wired::signed_in();
    w.list(&[
        store_event(1),
        at_store(2, 40, "Early", Time::constant(15, 30, 0, 0)),
        at_store(3, 50, "Close", Time::constant(17, 30, 0, 0)),
    ]);
    w.api.with(|s| {
        s.answer = clash();
        s.entries = entries_of(&[2, 3]);
    });
    assert!(
        w.entries
            .register(w.ran, 1, &[])
            .unwrap()
            .detail
            .starts_with("Close,")
    );
}

#[test]
fn test_a_clash_the_app_cant_place_stays_unnamed() {
    let hobby = StoreEvent {
        store_id: 20,
        store_name: "Hobby Port".to_owned(),
        ..store_event(2)
    };
    let cases = [
        // the clashing entry isn't among the store events
        vec![store_event(1)],
        // the event entered isn't either
        vec![hobby],
        // nothing close
        vec![
            store_event(1),
            at_store(2, 7, "Dragon Cards", Time::constant(23, 0, 0, 0)),
        ],
    ];
    for listed in cases {
        let w = Wired::signed_in();
        w.list(&listed);
        w.api.with(|s| {
            s.answer = clash();
            s.entries = entries_of(&[2]);
        });
        assert_eq!(
            w.entries.register(w.ran, 1, &[]).unwrap(),
            clash(),
            "{listed:?}"
        );
    }
}

#[test]
fn test_a_clash_with_tcg_plus_gone_meanwhile_uses_the_entries_known() {
    let w = Wired::signed_in();
    w.list(&[
        store_event(1),
        at_store(2, 20, "Hobby Port", Time::constant(18, 0, 0, 0)),
    ]);
    w.api.with(|s| s.entries = entries_of(&[2]));
    w.entries.refresh(None);
    *w.api.register_hook.lock().unwrap() = Some(Arc::new(|api, _, _| {
        api.with(|s| s.down = Some(SourceError::Unreachable("offline".to_owned())));
        Ok(clash())
    }));
    let (found, logged) = logs_at(tracing::Level::DEBUG, || {
        w.entries.register(w.ran, 1, &[]).unwrap()
    });
    assert!(found.detail.starts_with("Hobby Port,"), "{found:?}");
    assert!(logged.contains("unreadable to name the clash"), "{logged}");
}
