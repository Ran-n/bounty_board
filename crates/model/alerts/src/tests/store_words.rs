/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:19.208217
+ Revised: 	2026/12/15 20:24:19.208217
*/

//! The alert cases of `tests/domain/test_store_events.py` (A3 ported the rest with `model/stores`).

use crate::alert::{AlertKind, Restored};
use crate::text::AlertText;
use bounty_board_core::events::FieldChange;
use bounty_board_stores::StoreEvent;
use bounty_board_stores::testing::store_event;
use jiff::Timestamp;

fn text() -> AlertText<'static> {
    AlertText::shared()
}

fn event() -> StoreEvent {
    store_event(101)
}

fn opening() -> Timestamp {
    "2026-10-01T14:00:00Z".parse().unwrap()
}

#[test]
fn test_new_store_event_alert_reads_like_the_card() {
    let e = StoreEvent {
        capacity: Some(16),
        lottery: true,
        registration_opens_at: Some(opening()),
        ..event()
    };
    let a = text().new_store_event(&e);
    assert_eq!(
        (a.kind, a.store_event_id),
        (AlertKind::NewStoreEvent, Some(e.id))
    );
    assert_eq!(a.link, e.link());
    assert_eq!(a.headline, "NEW STORE EVENT: Dragon Cards 10 Oct 17:00");
    assert!(a.detail.contains("Entry: €5") && a.detail.contains("Places: 16 (lottery)"));
    assert!(a.detail.contains("Registration opens") && a.detail.ends_with(&e.link()));
}

#[test]
fn test_store_alert_leaves_out_unknown_details() {
    let e = StoreEvent {
        entry_fee: None,
        capacity: None,
        ..event()
    };
    let detail = text().new_store_event(&e).detail;
    assert!(
        !detail.contains("Entry") && !detail.contains("Places") && !detail.contains("Registration")
    );
}

#[test]
fn test_cancellation_is_its_own_alert_kind() {
    let change = [FieldChange::new("cancelled", "no", "yes")];
    let cancelled = StoreEvent {
        cancelled: true,
        ..event()
    };
    let a = text().store_event_changed(&cancelled, &change, Restored::No);
    assert_eq!(a.kind, AlertKind::StoreEventCancelled);
    assert!(a.headline.starts_with("CANCELLED"));
}

#[test]
fn test_changed_alert_lists_the_changes_and_restored_reads_back_on_the_list() {
    let change = [FieldChange::new("entry_fee", "€5", "€7")];
    let a = text().store_event_changed(&event(), &change, Restored::No);
    assert_eq!(a.kind, AlertKind::StoreEventChanged);
    assert!(a.detail.contains("Entry fee: €5 → €7") && a.store_event_id == Some(101));
    let back = text().store_event_changed(&event(), &[], Restored::Yes);
    assert!(back.headline.starts_with("BACK ON THE LIST"));
}

#[test]
fn test_store_reminder_says_when() {
    for (days, word) in [(0, "TODAY"), (1, "TOMORROW"), (3, "in 3d")] {
        let headline = text().store_reminder(&event(), days).headline;
        assert!(headline.contains(&format!("SOON ({word})")), "{headline}");
    }
}

#[test]
fn test_removed_and_registration_alerts() {
    let removed = text().store_event_removed(&event());
    assert_eq!(
        (removed.kind, removed.store_event_id),
        (AlertKind::StoreEventRemoved, Some(101))
    );
    let why = removed.detail.lines().nth(1).unwrap().to_owned();
    assert!(
        why.starts_with("  Why: it left TCG+ before it started"),
        "{why}"
    );
    let opens = StoreEvent {
        registration_opens_at: Some(opening()),
        ..event()
    };
    let opening = text().store_registration_opening(&opens);
    assert_eq!(opening.kind, AlertKind::StoreRegistrationOpening);
    assert!(opening.headline.contains("REGISTRATION OPENS"));
}

#[test]
fn test_a_registration_opening_without_a_known_moment_says_it_is_open() {
    let opening = text().store_registration_opening(&event());
    assert_eq!(opening.kind, AlertKind::StoreRegistrationOpening);
    assert!(opening.headline.contains("REGISTRATION OPEN"));
    assert!(!opening.headline.contains("REGISTRATION OPENS"));
}

#[test]
fn unit_a_free_event_and_a_cancelled_one_without_its_change_read_as_the_card() {
    let free = StoreEvent {
        entry_fee: Some(bounty_board_core::money::Money::new(0, "EUR")),
        ..event()
    };
    assert!(text().new_store_event(&free).detail.contains("Entry: Free"));
    let cancelled = StoreEvent {
        cancelled: true,
        ..event()
    };
    let moved = [FieldChange::new("address", "A", "B")];
    let a = text().store_event_changed(&cancelled, &moved, Restored::No);
    assert_eq!(a.kind, AlertKind::StoreEventChanged);
    assert!(a.detail.contains("Address: A → B"));
}
