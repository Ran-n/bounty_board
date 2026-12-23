/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:17.922935
+ Revised: 	2026/12/15 20:24:17.922935
*/

//! The notification log in memory (`testing::MemoryNotificationLog`), as the database keeps it.

use crate::log::{Delivery, NewNotification, NotificationLog};
use crate::testing::MemoryNotificationLog;
use bounty_board_core::store::StoreError;
use bounty_board_core::testing::start;
use jiff::ToSpan;

fn about(kind: &str) -> NewNotification {
    NewNotification {
        kind: kind.to_owned(),
        title: "t".to_owned(),
        body: "b".to_owned(),
        link: String::new(),
        regional_id: Some(1),
        page_url: Some("https://x.test/page".to_owned()),
        store_event_id: Some(5),
        product_id: Some(9),
    }
}

#[test]
fn unit_each_lookup_finds_what_was_sent_about_its_owner_since_a_moment() {
    let mut log = MemoryNotificationLog::default();
    log.add(&about("reminder"), start()).unwrap();
    let later = Some(start() + 1.hour());
    assert!(log.sent_since("reminder", 1, None).unwrap());
    assert!(!log.sent_since("reminder", 1, later).unwrap());
    assert!(
        log.sent_for_store_event("reminder", 5, Some(start()))
            .unwrap()
    );
    assert!(!log.sent_for_store_event("reminder", 6, None).unwrap());
    assert!(
        log.sent_for_page("reminder", "https://x.test/page", None)
            .unwrap()
    );
    assert!(
        !log.sent_for_page("test", "https://x.test/page", None)
            .unwrap()
    );
    assert!(log.sent_for_product("reminder", 9, None).unwrap());
    assert!(!log.sent_for_product("reminder", 9, later).unwrap());
}

#[test]
fn unit_alerts_are_read_newest_first_and_marked_read_once() {
    let mut log = MemoryNotificationLog::default();
    let first = log.add(&about("a"), start()).unwrap();
    let second = log.add(&about("b"), start()).unwrap();
    log.add_delivery(first, &Delivery::sent("toast"), start())
        .unwrap();
    let recent = log.recent(1).unwrap();
    assert_eq!(
        (recent.len(), recent[0].id, recent[0].kind.as_str()),
        (1, second, "b")
    );
    assert_eq!(
        log.recent(5).unwrap()[1].deliveries,
        [Delivery::sent("toast")]
    );
    assert_eq!(log.unread_count().unwrap(), 2);
    assert_eq!(log.mark_all_read(start()).unwrap(), 2);
    assert_eq!(
        (
            log.unread_count().unwrap(),
            log.mark_all_read(start()).unwrap()
        ),
        (0, 0)
    );
    assert!(log.recent(5).unwrap().iter().all(|n| n.read));
}

#[test]
fn unit_a_delivery_of_an_alert_never_logged_is_missing() {
    let mut log = MemoryNotificationLog::default();
    let refused = log.add_delivery(7, &Delivery::sent("toast"), start());
    assert!(
        matches!(refused, Err(StoreError::Missing(_))),
        "{refused:?}"
    );
}
