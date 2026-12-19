/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:00.033131
+ Revised: 	2026/12/15 15:19:00.033131
*/

//! Ports: where event data comes from (the official site), and where tournaments and prizes are kept.

use crate::prizes::{PrizeGallery, PrizePicture, PrizeTable, PrizeTier};
use bounty_board_core::diff::{Diff, StoredPage, StoredRegional};
use bounty_board_core::events::{EventPage, FieldChange, Regional};
use bounty_board_core::failures::SourceError;
use bounty_board_core::store::StoreError;
use bounty_board_core::tracking::{TrackedPage, TrackedRegional};
use jiff::Timestamp;
use std::collections::BTreeMap;

/// What one tournament page lists: its events, and the prize table and pictures they share.
///
/// `missed` counts the venues the page names that did not become events: a layout the parser doesn't know. It is
/// never silently zero for such a page; the check reports it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegionalsPage {
    pub regionals: Vec<Regional>,
    pub prizes: PrizeTable,
    pub pictures: PrizeGallery,
    pub missed: usize,
}

/// Port: where event data comes from. Every read fails with a [`SourceError`]: unreachable, gone (`Missing`), or
/// read but empty (`Layout`).
pub trait EventSource: Send + Sync {
    /// The site's events list.
    fn events_url(&self) -> &str;

    fn fetch_event_pages(&self) -> Result<Vec<EventPage>, SourceError>;

    /// URLs of the pages that may list tournaments with venues (Regionals, Treasure Cups, ...).
    fn tournament_pages(&self, pages: &[EventPage]) -> Vec<String>;

    fn fetch_regionals(&self, page_url: &str) -> Result<RegionalsPage, SourceError>;

    /// Where the event a page describes takes place, one address per venue; empty when the page doesn't say.
    fn fetch_locations(&self, page_url: &str) -> Result<Vec<String>, SourceError>;
}

/// A change and when it was detected, newest first in the lists that hold them.
pub type DatedChange = (Timestamp, FieldChange);

/// The event pages and tournaments read so far, with their change history.
pub trait EventStore {
    fn is_empty(&mut self) -> Result<bool, StoreError>;

    /// Every stored page by URL, removed ones included.
    fn stored_pages(&mut self) -> Result<BTreeMap<String, StoredPage>, StoreError>;

    fn apply_page_diff(
        &mut self,
        diff: &Diff<String, EventPage>,
        now: Timestamp,
    ) -> Result<(), StoreError>;

    fn pages(&mut self) -> Result<Vec<TrackedPage>, StoreError>;

    fn add_page_changes(
        &mut self,
        url: &str,
        changes: &[FieldChange],
        now: Timestamp,
    ) -> Result<(), StoreError>;

    /// A page's changes, newest first.
    fn page_changes(&mut self, url: &str) -> Result<Vec<DatedChange>, StoreError>;

    /// The tournaments stored for one page, in the order they were first stored.
    fn stored_regionals(&mut self, page_url: &str) -> Result<Vec<StoredRegional>, StoreError>;

    /// Stores `diff`; returns the new tournaments' IDs in the order of `diff.added`.
    fn apply_regional_diff(
        &mut self,
        diff: &Diff<i64, Regional>,
        now: Timestamp,
    ) -> Result<Vec<i64>, StoreError>;

    /// Every tournament, in the order first stored.
    fn regionals(&mut self) -> Result<Vec<TrackedRegional>, StoreError>;

    /// When `field` of a tournament last changed; `None` when it never did.
    fn last_change(
        &mut self,
        regional_id: i64,
        field: &str,
    ) -> Result<Option<Timestamp>, StoreError>;

    /// A tournament's changes, newest first.
    fn changes(&mut self, regional_id: i64) -> Result<Vec<DatedChange>, StoreError>;
}

/// Prize tables and prize pictures per tournament page.
pub trait PrizeStore {
    /// Every page's prize table, by page URL.
    fn all(&mut self) -> Result<BTreeMap<String, PrizeTable>, StoreError>;

    /// Stores `table` as the page's prizes, dropping whatever was there.
    fn replace(&mut self, page_url: &str, table: &[PrizeTier]) -> Result<(), StoreError>;

    /// Every page's prize pictures, by page URL.
    fn pictures(&mut self) -> Result<BTreeMap<String, PrizeGallery>, StoreError>;

    /// Stores `gallery` as the page's prize pictures, dropping whatever was there.
    fn replace_pictures(
        &mut self,
        page_url: &str,
        gallery: &[PrizePicture],
    ) -> Result<(), StoreError>;
}

/// A unit of work with the events (Python's `uow.events`).
pub trait Events {
    fn events(&mut self) -> &mut dyn EventStore;
}

/// A unit of work with the prizes (Python's `uow.prizes`).
pub trait Prizes {
    fn prizes(&mut self) -> &mut dyn PrizeStore;
}
