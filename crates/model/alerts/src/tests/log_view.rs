/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:40:43.020476
+ Revised: 	2026/12/21 02:26:43.034634
*/

//! The Alerts tab's rules: each kind's mark, the open entries and the delivery chips.

use crate::alert::AlertKind;
use crate::delivery_words::PlayerNames;
use crate::log::{Delivery, NotificationRecord};
use crate::log_view::{
    AlertMark, AlertTone, KindLook, OpenAlerts, PLAIN_LOOK, anything_unread, delivery_chip,
    delivery_chip_in, delivery_hint, delivery_hint_in, look_of,
};
use bounty_board_core::testing::start;
use bounty_board_i18n::Translator;
use std::collections::{BTreeSet, HashSet};

fn unread(id: i64) -> NotificationRecord {
    NotificationRecord {
        id,
        created_at: start(),
        kind: AlertKind::NewProduct.value().to_owned(),
        title: "OP-15 announced".to_owned(),
        body: "A new booster.".to_owned(),
        link: String::new(),
        read: false,
        deliveries: Vec::new(),
    }
}

fn read(id: i64) -> NotificationRecord {
    NotificationRecord {
        read: true,
        ..unread(id)
    }
}

/// The Python app's mark and colour of each kind, the kinds that share them together.
const LOOKS: [(AlertMark, AlertTone, &[AlertKind]); 10] = [
    (
        AlertMark::FiberNew,
        AlertTone::New,
        &[AlertKind::NewEvent, AlertKind::NewRegional],
    ),
    (
        AlertMark::EditCalendar,
        AlertTone::Changed,
        &[
            AlertKind::EventChanged,
            AlertKind::RegionalChanged,
            AlertKind::StoreEventChanged,
        ],
    ),
    (
        AlertMark::EventBusy,
        AlertTone::Removed,
        &[
            AlertKind::EventRemoved,
            AlertKind::RegionalRemoved,
            AlertKind::StoreEventCancelled,
            AlertKind::StoreEventRemoved,
        ],
    ),
    (
        AlertMark::Alarm,
        AlertTone::Soon,
        &[
            AlertKind::Reminder,
            AlertKind::StoreReminder,
            AlertKind::ProductReleaseSoon,
        ],
    ),
    (
        AlertMark::HowToReg,
        AlertTone::Info,
        &[
            AlertKind::RegistrationOpening,
            AlertKind::StoreRegistrationOpening,
        ],
    ),
    (
        AlertMark::Warning,
        AlertTone::Danger,
        &[AlertKind::SiteWarning],
    ),
    (
        AlertMark::Storefront,
        AlertTone::New,
        &[AlertKind::NewStoreEvent],
    ),
    (AlertMark::AlarmOn, AlertTone::New, &[AlertKind::AutoEntry]),
    (
        AlertMark::NewReleases,
        AlertTone::New,
        &[AlertKind::NewProduct],
    ),
    (
        AlertMark::Edit,
        AlertTone::Changed,
        &[AlertKind::ProductChanged],
    ),
];

#[test]
fn unit_every_kind_but_the_summary_and_the_test_has_a_look_of_its_own() {
    let plain: Vec<AlertKind> = AlertKind::ALL
        .into_iter()
        .filter(|kind| kind.look().is_none())
        .collect();
    assert_eq!(plain, [AlertKind::Summary, AlertKind::Test]);
    let marks: HashSet<AlertMark> = AlertKind::ALL
        .into_iter()
        .filter_map(AlertKind::look)
        .map(|look| look.mark)
        .collect();
    assert!(
        !marks.contains(&AlertMark::Notifications),
        "the plain mark is no kind's own"
    );
}

#[test]
fn unit_each_kind_has_the_python_apps_mark_and_colour() {
    let mut looked = 0;
    let bag = (
        AlertMark::ShoppingBag,
        AlertTone::Info,
        &[AlertKind::ProductReleased][..],
    );
    for (mark, tone, kinds) in LOOKS.into_iter().chain([bag]) {
        for kind in kinds {
            let expected = KindLook {
                mark,
                tone: Some(tone),
            };
            assert_eq!(kind.look(), Some(expected), "{kind:?}");
            looked += 1;
        }
    }
    assert_eq!(AlertKind::Summary.look(), None);
    assert_eq!(AlertKind::Test.look(), None);
    assert_eq!(looked + 2, AlertKind::ALL.len(), "every kind is checked");
}

#[test]
fn unit_a_logged_kind_is_looked_up_by_its_stored_name() {
    assert_eq!(look_of("new_product").mark, AlertMark::NewReleases);
    assert_eq!(look_of("summary"), PLAIN_LOOK);
    assert_eq!(look_of("from_the_future"), PLAIN_LOOK);
    assert_eq!(PLAIN_LOOK.tone, None);
}

#[test]
fn unit_mark_all_read_has_something_to_do_while_one_is_unread() {
    assert!(!anything_unread(&[]));
    assert!(!anything_unread(&[read(1)]));
    assert!(anything_unread(&[read(1), unread(2)]));
}

#[test]
fn unit_an_entry_opens_and_closes_and_only_existing_ones_are_remembered() {
    let mut open = OpenAlerts::new(&[2, 9]);
    assert!(open.is_open(2) && open.is_open(9) && !open.is_open(1));
    open.toggle(1);
    open.toggle(9);
    assert!(open.is_open(1) && !open.is_open(9));
    assert_eq!(
        open.remembered(None),
        [1, 2],
        "kept while the log was not read"
    );
    let existing = BTreeSet::from([2, 3]);
    assert_eq!(open.remembered(Some(&existing)), [2]);
    assert_eq!(OpenAlerts::default(), OpenAlerts::new(&[]));
}

#[test]
fn unit_a_chip_names_the_channel_and_says_whether_it_went_out() {
    let english = Translator::bundled();
    let names: PlayerNames = [(3, "ana".to_owned())].into();
    let sent = Delivery::sent("email → #3");
    let failed = Delivery::failed("telegram", "timed out");
    assert_eq!(delivery_chip_in(&english, &sent, &names), "Email → ana ✓");
    assert_eq!(delivery_chip_in(&english, &failed, &names), "Telegram ✗");
    assert_eq!(delivery_hint_in(&english, &sent), "Delivered");
    assert_eq!(delivery_hint_in(&english, &failed), "timed out");
    bounty_board_i18n::choose("en");
    assert_eq!(delivery_chip(&failed, &PlayerNames::new()), "Telegram ✗");
    assert_eq!(delivery_hint(&failed), "timed out");
}
