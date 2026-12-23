/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:50:33.896929
+ Revised: 	2026/12/20 16:31:47.813652
*/

//! Event pages that don't exist, as a site check would have stored them by 2026-10-04.

use crate::{EventsData, Services};
use bounty_board_core::{
    events::EventPage,
    store::StoreError,
    testing::{FakeClock, start},
    tracking::TrackedPage,
};
use bounty_board_settings::{
    Browsers,
    testing::{FakeBrowserCatalog, FakeSettings},
};
use jiff::ToSpan;
use std::{
    sync::{Arc, Mutex},
    thread,
};

/// What the tab reads; a read on the thread the window runs on fails the test.
pub struct FakeEvents {
    pages: Mutex<Result<Vec<TrackedPage>, StoreError>>,
    window: thread::ThreadId,
}

impl FakeEvents {
    fn new(pages: Vec<TrackedPage>) -> Self {
        Self {
            pages: Mutex::new(Ok(pages)),
            window: thread::current().id(),
        }
    }

    pub fn returns(&self, pages: Result<Vec<TrackedPage>, StoreError>) {
        *self.pages.lock().expect("the pages") = pages;
    }
}

impl EventsData for FakeEvents {
    fn pages(&self) -> Result<Vec<TrackedPage>, StoreError> {
        assert_ne!(thread::current().id(), self.window, "read on the UI thread");
        self.pages.lock().expect("the pages").clone()
    }
}

pub struct World {
    pub data: Arc<FakeEvents>,
    pub settings: Arc<FakeSettings>,
    pub clock: FakeClock,
}

impl World {
    pub fn new(pages: Vec<TrackedPage>) -> Self {
        Self {
            data: Arc::new(FakeEvents::new(pages)),
            settings: Arc::default(),
            clock: FakeClock::default(),
        }
    }

    pub fn services(&self) -> Services {
        let installed = FakeBrowserCatalog::new(Vec::new());
        let browsers = Browsers::new(Arc::new(installed), self.settings.clone());
        Services {
            data: self.data.clone(),
            settings: self.settings.clone(),
            browsers: Arc::new(browsers),
            clock: Arc::new(self.clock.clone()),
        }
    }
}

fn tracked(name: &str, title: &str, (kind, period): (&str, &str)) -> TrackedPage {
    TrackedPage {
        page: EventPage {
            url: format!("https://example.test/events/{name}.html"),
            title: title.to_owned(),
            kind: kind.to_owned(),
            period: period.to_owned(),
        },
        first_seen: start(),
        removed_at: None,
        last_changed_at: None,
    }
}

/// The six pages of the ported tests: one of each level, and of each group.
pub fn six() -> Vec<TrackedPage> {
    let of = |name, title, kind, period| tracked(name, title, (kind, period));
    vec![
        of(
            "store",
            "Store Tournament Vol. 4",
            "Tournament",
            "October 1 – 31, 2026",
        ),
        of(
            "shop",
            "Pirates League Official Shop",
            "Official Shop Only",
            "Sep – Nov, 2026",
        ),
        of(
            "cup",
            "Treasure Cup December 2026",
            "Tournament",
            "December 2026 onwards",
        ),
        of("finals", "Finals Season 2", "Tournament", "January 2027"),
        of(
            "old",
            "Treasure Cup August 2026",
            "Tournament",
            "August 2026",
        ),
        of("tba", "Spiel Essen", "Convention Event", "To be announced"),
    ]
}

/// A fuller list, some of it old, changed or gone, for what is looked at.
pub fn many() -> Vec<TrackedPage> {
    let mut pages = six();
    let long = "ONE PIECE CARD GAME CHAMPIONSHIP 26-27 Regionals Season 2 Side Event for Europe, Oceania and Latin America";
    let kinds = "Tournament, Official Shop Only, Convention Event";
    pages.push(tracked(
        "side",
        long,
        (kinds, "November 14, 2026 – February 28, 2027"),
    ));
    for number in 1..=9 {
        let (name, title) = (
            format!("party-{number}"),
            format!("Pirates Party Vol. {number}"),
        );
        let mut party = tracked(&name, &title, ("Regularly Held Events", "July 2026"));
        party.first_seen = start() - (24 * 60).hours();
        pages.push(party);
    }
    pages[1].last_changed_at = Some(start() - 30.hours());
    pages[4].first_seen = start() - (24 * 40).hours();
    pages[5].removed_at = Some(start() - 50.hours());
    pages[15].removed_at = Some(start() - 80.hours());
    pages
}
