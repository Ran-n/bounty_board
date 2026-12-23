/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:14.199514
+ Revised: 	2026/12/15 16:23:24.177591
*/

//! The official site in memory, and the prize table and pictures every fake tournament page shows.

use super::locked;
use crate::ports::{EventSource, RegionalsPage};
use crate::prizes::{PrizeGallery, PrizePicture, PrizeTable, PrizeTier};
use bounty_board_core::events::{EventPage, Regional};
use bounty_board_core::failures::SourceError;
use bounty_board_core::testing::EVENTS_URL;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// The prize table of every fake page unless a test gives another (Python's `PRIZES`).
pub const PRIZES: [(&str, &[&str]); 2] = [
    ("Participation", &["Booster Pack x6"]),
    (
        "Champion",
        &["Promotion Playmat x1", "Champion Card Set x1"],
    ),
];

/// The prize pictures of every fake page (Python's `PICTURES`).
pub const PICTURES: [(&str, &[&str]); 2] = [
    ("Promotion Playmat", &["https://img.test/playmat.webp"]),
    (
        "Event Pack Vol.9",
        &["https://img.test/pack.webp", "https://img.test/card1.webp"],
    ),
];

/// [`PRIZES`] as a table.
pub fn prizes() -> PrizeTable {
    PRIZES
        .iter()
        .map(|(label, items)| PrizeTier::new(label, items))
        .collect()
}

/// [`PICTURES`] as a gallery.
pub fn prize_pictures() -> PrizeGallery {
    PICTURES
        .iter()
        .map(|(caption, urls)| PrizePicture::new(caption, urls))
        .collect()
}

/// What the fake site answers; a page missing from a map answers empty.
#[derive(Debug, Clone, Default)]
pub struct SiteAnswers {
    pub pages: Option<Result<Vec<EventPage>, SourceError>>,
    pub regionals: BTreeMap<String, Result<Vec<Regional>, SourceError>>,
    pub prizes: BTreeMap<String, PrizeTable>,
    /// The prize pictures of a page; [`prize_pictures`] for one missing here.
    pub pictures: BTreeMap<String, PrizeGallery>,
    pub locations: BTreeMap<String, Result<Vec<String>, SourceError>>,
    pub missed: BTreeMap<String, usize>,
}

/// The official site as a test sets it up (Python's `FakeSource`).
#[derive(Debug, Default)]
pub struct FakeEventSource {
    pub answers: Mutex<SiteAnswers>,
    /// Pages whose location was asked for, in order.
    pub located: Mutex<Vec<String>>,
}

impl FakeEventSource {
    /// Changes what the site answers from now on.
    pub fn set(&self, change: impl FnOnce(&mut SiteAnswers)) {
        change(&mut locked(&self.answers));
    }

    pub fn located(&self) -> Vec<String> {
        locked(&self.located).clone()
    }
}

impl EventSource for FakeEventSource {
    fn events_url(&self) -> &str {
        EVENTS_URL
    }

    fn fetch_event_pages(&self) -> Result<Vec<EventPage>, SourceError> {
        locked(&self.answers)
            .pages
            .clone()
            .unwrap_or_else(|| Ok(Vec::new()))
    }

    fn tournament_pages(&self, pages: &[EventPage]) -> Vec<String> {
        let mut urls: Vec<String> = pages
            .iter()
            .filter(|page| page.url.contains("regional") || page.url.contains("treasure"))
            .map(|page| page.url.clone())
            .collect();
        urls.sort();
        urls
    }

    fn fetch_regionals(&self, page_url: &str) -> Result<RegionalsPage, SourceError> {
        let answers = locked(&self.answers);
        let regionals = answers
            .regionals
            .get(page_url)
            .cloned()
            .unwrap_or_else(|| Ok(Vec::new()))?;
        Ok(RegionalsPage {
            regionals,
            prizes: answers.prizes.get(page_url).cloned().unwrap_or_else(prizes),
            pictures: answers
                .pictures
                .get(page_url)
                .cloned()
                .unwrap_or_else(prize_pictures),
            missed: answers.missed.get(page_url).copied().unwrap_or(0),
        })
    }

    fn fetch_locations(&self, page_url: &str) -> Result<Vec<String>, SourceError> {
        locked(&self.located).push(page_url.to_owned());
        locked(&self.answers)
            .locations
            .get(page_url)
            .cloned()
            .unwrap_or_else(|| Ok(Vec::new()))
    }
}
