/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:46:39.060260
+ Revised: 	2026/12/21 01:46:39.060260
*/

//! A log of alerts that were never sent, as a check would have written it by 2026-10-04.

use super::fake::FakeAlerts;
use crate::Services;
use bounty_board_alerts::{AlertKind, Delivery, NotificationRecord};
use bounty_board_core::testing::{FakeClock, start};
use bounty_board_settings::{
    Browsers,
    testing::{FakeBrowserCatalog, FakeSettings},
};
use jiff::ToSpan;
use std::sync::Arc;

pub struct World {
    pub data: Arc<FakeAlerts>,
    pub settings: Arc<FakeSettings>,
    pub catalog: Arc<FakeBrowserCatalog>,
    pub clock: FakeClock,
}

impl World {
    pub fn new(records: Vec<NotificationRecord>) -> Self {
        Self {
            data: Arc::new(FakeAlerts::new(records)),
            settings: Arc::default(),
            catalog: Arc::new(FakeBrowserCatalog::new(Vec::new())),
            clock: FakeClock::new(start()),
        }
    }

    pub fn services(&self) -> Services {
        let browsers = Browsers::new(self.catalog.clone(), self.settings.clone());
        Services {
            data: self.data.clone(),
            settings: self.settings.clone(),
            browsers: Arc::new(browsers),
            clock: Arc::new(self.clock.clone()),
        }
    }
}

/// An alert of `kind`, logged two hours before the clock's start, unread, delivered nowhere.
pub fn record(id: i64, kind: AlertKind, title: &str) -> NotificationRecord {
    NotificationRecord {
        id,
        created_at: start() - 2.hours(),
        kind: kind.value().to_owned(),
        title: title.to_owned(),
        body: String::new(),
        link: String::new(),
        read: false,
        deliveries: Vec::new(),
    }
}

/// The alert of the ported tests: a new product, with a link, that Telegram failed to deliver.
pub fn booster() -> NotificationRecord {
    NotificationRecord {
        body: "A new booster.".to_owned(),
        link: "https://example.test/p".to_owned(),
        deliveries: vec![Delivery::failed("telegram", "timed out")],
        ..record(1, AlertKind::NewProduct, "OP-15 announced")
    }
}

/// What a first check logs: the summary and a new tournament, both unread.
pub fn seeded() -> Vec<NotificationRecord> {
    let summary = NotificationRecord {
        body: "Upcoming tournaments:\n- Porto, Portugal · October 10, 2026\n- Bordeaux, France · November 7-8, 2026"
            .to_owned(),
        deliveries: vec![Delivery::sent("fake")],
        ..record(2, AlertKind::Summary, "Bounty Board: Watching 2 events")
    };
    let porto = NotificationRecord {
        body: "Porto, Portugal\nOctober 10, 2026 · Soon · Europe".to_owned(),
        link: "https://reg.test/1".to_owned(),
        deliveries: vec![Delivery::sent("fake")],
        ..record(1, AlertKind::NewRegional, "New Regional: Porto, Portugal")
    };
    vec![summary, porto]
}

/// The alerts of every other look, the oldest last: the first three unread.
const OTHERS: [(AlertKind, &str); 7] = [
    (
        AlertKind::SiteWarning,
        "The event list could not be read: the site changed its layout",
    ),
    (
        AlertKind::RegistrationOpening,
        "Registration opens tomorrow: Porto, Portugal",
    ),
    (AlertKind::Reminder, "In 3 days: Bordeaux, France (Nov 7-8)"),
    (
        AlertKind::StoreEventChanged,
        "Changed: Sunday Standard at Hobby Port, now 17:00",
    ),
    (
        AlertKind::RegionalRemoved,
        "Removed from the site: Sydney, Australia",
    ),
    (
        AlertKind::AutoEntry,
        "Entered Ana in the Saturday Standard at Card Harbour",
    ),
    (
        AlertKind::ProductReleased,
        "Out today: Premium Booster The Best Vol. 3",
    ),
];

/// The `at`th of [`OTHERS`], sent to Ana and the desktop five hours after the one before.
fn other(at: i64, (kind, title): (AlertKind, &str)) -> NotificationRecord {
    NotificationRecord {
        created_at: start() - (5 * (at + 1)).hours(),
        read: at >= 3,
        body: format!("{title}.\nSee the app for details."),
        deliveries: vec![Delivery::sent("email → #3"), Delivery::sent("toast")],
        ..record(10 + at, kind, title)
    }
}

/// A fuller log, of every look an entry has, for what is looked at: six unread.
pub fn many() -> Vec<NotificationRecord> {
    let mut log = seeded();
    let numbered = (0..).zip(OTHERS);
    log.extend(numbered.map(|(at, alert)| other(at, alert)));
    let refused = Delivery::failed("telegram", "Unauthorized: the bot token was refused");
    log[3].deliveries.push(refused);
    log.push(NotificationRecord {
        id: 99,
        ..booster()
    });
    log
}
