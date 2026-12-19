/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:16.826787
+ Revised: 	2026/12/20 00:11:08.707063
*/

//! The notification log: alerts, their deliveries, what they are about, read state.

use super::products::product_diff;
use super::store_events::store_diff;
use super::{Scratch, committed, later, listening, ok, only, seed, t0, t1};
use bounty_board_alerts::log::{Delivery, NewNotification, Notifications};
use bounty_board_core::diff::diff_pages;
use bounty_board_core::testing::{REG_URL, page, regional};
use bounty_board_events::ports::Events;
use bounty_board_products::testing::product;
use bounty_board_stores::testing::store_event;
use jiff::SignedDuration;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

fn alert(kind: &str, title: &str) -> NewNotification {
    NewNotification {
        kind: kind.to_owned(),
        title: title.to_owned(),
        body: "body".to_owned(),
        ..NewNotification::default()
    }
}

fn a_second_after(moment: jiff::Timestamp) -> jiff::Timestamp {
    later(moment, SignedDuration::from_secs(1))
}

#[test]
fn test_notifications_deliveries_and_read_state() {
    let scratch = Scratch::new();
    let [rid] = seed(&scratch, &[regional()])[..] else {
        panic!("one tournament")
    };
    let (first, second) = committed(&scratch, |work| {
        let log = work.notifications();
        let reminder = NewNotification {
            link: "https://l".to_owned(),
            regional_id: Some(rid),
            ..alert("reminder", "SOON")
        };
        let first = ok(log.add(&reminder, t0()));
        let second = ok(log.add(&alert("summary", "Hi"), t1()));
        ok(log.add_delivery(first, &Delivery::sent("toast"), t0()));
        ok(log.add_delivery(first, &Delivery::failed("email", "smtp down"), t0()));
        ok(log.add_delivery(first, &Delivery::sent("email"), t1())); // a retry replaces
        (first, second)
    });
    let mut work = scratch.work();
    let log = work.notifications();
    let recent = ok(log.recent(10));
    assert_eq!(
        recent.iter().map(|n| n.id).collect::<Vec<_>>(),
        vec![second, first]
    );
    assert_eq!(
        recent[1].deliveries,
        vec![Delivery::sent("email"), Delivery::sent("toast")]
    );
    assert_eq!(ok(log.unread_count()), 2);
    assert!(ok(log.sent_since("reminder", rid, None)));
    assert!(ok(log.sent_since("reminder", rid, Some(t0()))));
    assert!(!ok(log.sent_since("reminder", rid, Some(t1()))));
    assert!(!ok(log.sent_since("registration_opening", rid, None)));
    assert_eq!(ok(log.mark_all_read(t1())), 2);
    assert_eq!(ok(log.unread_count()), 0);
}

#[test]
fn unit_recent_keeps_only_the_latest_and_their_deliveries() {
    let scratch = Scratch::new();
    let ids = committed(&scratch, |work| {
        let log = work.notifications();
        let ids: Vec<i64> = (0..3)
            .map(|n| ok(log.add(&alert("summary", &n.to_string()), t0())))
            .collect();
        ok(log.add_delivery(ids[0], &Delivery::sent("toast"), t0()));
        ok(log.add_delivery(ids[2], &Delivery::failed("telegram", "blocked"), t0()));
        ids
    });
    let recent = ok(scratch.work().notifications().recent(2));
    assert_eq!(
        recent.iter().map(|n| n.id).collect::<Vec<_>>(),
        vec![ids[2], ids[1]]
    );
    assert_eq!(
        recent[0].deliveries,
        vec![Delivery::failed("telegram", "blocked")]
    );
    assert!(recent[1].deliveries.is_empty() && !recent[0].read);
    assert_eq!(ok(scratch.work().notifications().recent(0)), vec![]);
}

#[test]
fn regression_an_alert_is_never_read_without_the_delivery_committed_with_it() {
    let scratch = Arc::new(Scratch::new());
    let (writer, read) = (Arc::clone(&scratch), AtomicUsize::new(0));
    // Another thread's alert and its delivery, committed together between the two reads of `recent`.
    let commit_before_the_second_read = move |_: &str| {
        if read.fetch_add(1, Ordering::SeqCst) == 1 {
            committed(&writer, |work| {
                let log = work.notifications();
                let id = ok(log.add(&alert("summary", "new"), t1()));
                ok(log.add_delivery(id, &Delivery::sent("toast"), t1()));
            });
        }
    };
    committed(&scratch, |work| {
        let log = work.notifications();
        let id = ok(log.add(&alert("summary", "old"), t0()));
        ok(log.add_delivery(id, &Delivery::sent("toast"), t0()));
    });
    let recent = listening(&mut scratch.work(), commit_before_the_second_read, |work| {
        ok(work.notifications().recent(10))
    });
    assert!(!recent.is_empty());
    for alert in recent {
        assert_eq!(
            alert.deliveries,
            vec![Delivery::sent("toast")],
            "{}",
            alert.title
        );
    }
    let both = ok(scratch.work().notifications().recent(10));
    assert_eq!(both.len(), 2, "the second alert was committed meanwhile");
}

#[test]
fn test_notifications_remember_store_events_and_survive_their_deletion() {
    let scratch = Scratch::new();
    store_diff(&scratch, &[store_event(101)], &[], t0());
    committed(&scratch, |work| {
        let about = NewNotification {
            store_event_id: Some(101),
            ..alert("store_reminder", "t")
        };
        ok(work.notifications().add(&about, t1()));
    });
    let mut work = scratch.work();
    let log = work.notifications();
    assert!(ok(log.sent_for_store_event("store_reminder", 101, None)));
    assert!(ok(log.sent_for_store_event(
        "store_reminder",
        101,
        Some(t1())
    )));
    assert!(!ok(log.sent_for_store_event(
        "store_reminder",
        101,
        Some(a_second_after(t1()))
    )));
    assert!(!ok(log.sent_for_store_event("store_reminder", 102, None)));
    assert!(!ok(log.sent_since("store_reminder", 101, None))); // a regional ID is something else
    drop(work);
    let raw = scratch.raw();
    ok(raw
        .execute("DELETE FROM store_event", [])
        .map_err(crate::errors::failed));
    assert_eq!(
        scratch.count("SELECT COUNT(*) FROM notification WHERE store_event_id IS NULL"),
        1
    );
}

#[test]
fn test_notifications_remember_their_product_and_go_when_it_does() {
    let scratch = Scratch::new();
    let id = only(product_diff(&scratch, &[product()], t0())).id;
    committed(&scratch, |work| {
        let about = NewNotification {
            product_id: Some(id),
            ..alert("product_released", "t")
        };
        ok(work.notifications().add(&about, t1()));
    });
    let mut work = scratch.work();
    let log = work.notifications();
    assert!(ok(log.sent_for_product("product_released", id, None)));
    assert!(ok(log.sent_for_product("product_released", id, Some(t1()))));
    assert!(!ok(log.sent_for_product(
        "product_released",
        id,
        Some(a_second_after(t1()))
    )));
    assert!(!ok(log.sent_for_product("product_released", id + 1, None)));
    assert!(!ok(log.sent_for_product("product_release_soon", id, None)));
    drop(work);
    ok(scratch
        .raw()
        .execute("DELETE FROM product", [])
        .map_err(crate::errors::failed));
    assert_eq!(
        scratch.count("SELECT COUNT(*) FROM notification WHERE product_id IS NULL"),
        1
    );
}

#[test]
fn test_notifications_remember_their_page() {
    let scratch = Scratch::new();
    let (a, b) = (
        page(REG_URL),
        page("https://example.test/events/other.html"),
    );
    committed(&scratch, |work| {
        ok(work
            .events()
            .apply_page_diff(&diff_pages(&[], &[a.clone(), b.clone()]), t0()));
        let about = NewNotification {
            page_url: Some(a.url.clone()),
            ..alert("site_warning", "t")
        };
        ok(work.notifications().add(&about, t1()));
    });
    let mut work = scratch.work();
    let log = work.notifications();
    assert!(ok(log.sent_for_page("site_warning", &a.url, None)));
    assert!(ok(log.sent_for_page("site_warning", &a.url, Some(t1()))));
    assert!(!ok(log.sent_for_page(
        "site_warning",
        &a.url,
        Some(a_second_after(t1()))
    )));
    assert!(!ok(log.sent_for_page("site_warning", &b.url, None)));
    assert!(!ok(log.sent_for_page("new_event", &a.url, None)));
}
