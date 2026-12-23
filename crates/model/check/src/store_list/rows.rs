/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:35.175794
+ Revised: 	2026/12/21 02:15:35.175794
*/

//! The rows the Stores tab lays out: its events by day, or a store's page.

use crate::board::StoreEventView;
use bounty_board_core::store_event_kinds::store_event_kinds;
use jiff::Timestamp;
use jiff::civil::Date;

/// A row of the list or of a store's page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreRow<T> {
    /// The open store's own details.
    Header,
    /// The title of the events of one day.
    Day(Date),
    /// The title of the open store's events that are over.
    PastEvents,
    /// Said by an open store without events to come.
    NoneUpcoming,
    Card(T),
}

impl<T> StoreRow<T> {
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> StoreRow<U> {
        match self {
            Self::Header => StoreRow::Header,
            Self::Day(day) => StoreRow::Day(day),
            Self::PastEvents => StoreRow::PastEvents,
            Self::NoneUpcoming => StoreRow::NoneUpcoming,
            Self::Card(card) => StoreRow::Card(f(card)),
        }
    }
}

/// What the open store's page says of it.
#[derive(Debug, Clone, PartialEq)]
pub struct StoreSummary {
    /// Its addresses, each once.
    pub addresses: Vec<String>,
    pub upcoming: usize,
    pub past: usize,
    pub distance_km: Option<f64>,
    /// The types of its events, in the menu's order.
    pub kinds: Vec<String>,
}

/// Every event of one store, in their order, whatever the filters.
pub fn store_events(views: &[StoreEventView], store_id: i64) -> Vec<&StoreEventView> {
    let own = views.iter().filter(|view| view.event.store_id == store_id);
    own.collect()
}

/// The events `shown`, under a title for each day they start on (in the store's own time).
pub fn by_day<T: Copy>(shown: &[T], day_of: impl Fn(T) -> Date) -> Vec<StoreRow<T>> {
    let mut rows = Vec::new();
    let mut last = None;
    for &card in shown {
        let day = day_of(card);
        if last != Some(day) {
            rows.push(StoreRow::Day(day));
            last = Some(day);
        }
        rows.push(StoreRow::Card(card));
    }
    rows
}

/// The rows of the list.
pub fn list_rows<'v>(shown: &[&'v StoreEventView]) -> Vec<StoreRow<&'v StoreEventView>> {
    by_day(shown, |view| view.event.starts_at.date())
}

/// The rows of a store's page: its details, its events to come by day, then those over, the latest first.
pub fn store_rows<'v>(
    own: &[&'v StoreEventView],
    now: Timestamp,
) -> Vec<StoreRow<&'v StoreEventView>> {
    let (past, upcoming): (Vec<_>, Vec<_>) = own.iter().partition(|view| view.is_past(now));
    let mut rows = vec![StoreRow::Header];
    if upcoming.is_empty() {
        rows.push(StoreRow::NoneUpcoming);
    }
    rows.extend(list_rows(&upcoming));
    if !past.is_empty() {
        rows.push(StoreRow::PastEvents);
        rows.extend(past.into_iter().rev().map(StoreRow::Card));
    }
    rows
}

/// What the open store's page says of it; `None` when it has no events listed.
pub fn store_summary(own: &[&StoreEventView], now: Timestamp) -> Option<StoreSummary> {
    let first = own.first()?;
    let mut addresses: Vec<String> = Vec::new();
    for view in own {
        let address = &view.event.address;
        if !address.is_empty() && !addresses.contains(address) {
            addresses.push(address.clone());
        }
    }
    let past = own.iter().filter(|view| view.is_past(now)).count();
    let kinds: Vec<String> = own.iter().map(|view| view.event.kind()).collect();
    Some(StoreSummary {
        addresses,
        upcoming: own.len() - past,
        past,
        distance_km: first.distance_km,
        kinds: store_event_kinds(kinds.iter().map(String::as_str)),
    })
}
