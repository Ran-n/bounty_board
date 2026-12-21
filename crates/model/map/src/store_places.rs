/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:44:01.688614
+ Revised: 	2026/12/21 01:44:01.688614
*/

//! Store events on the Map tab (the Python app's `ui/views/map_stores.py`): one place per store, its upcoming events
//! together, and the words of its pin.

use crate::venues::{count, written};
use bounty_board_check::StoreEventView;
use bounty_board_i18n::tn;
use bounty_board_stores::StoreEvent;
use jiff::Timestamp;

/// One store's upcoming events, soonest first, all at the store's coordinates.
pub type StorePlace = Vec<StoreEventView>;

/// The longest store name on a pin's label; a longer one is cut with an ellipsis.
pub const STORE_NAME_CHARS: usize = 20;

/// Upcoming, still listed, located store events grouped by store; every one of the focused store.
pub fn store_places(
    views: &[StoreEventView],
    now: Timestamp,
    focus_store: Option<i64>,
) -> Vec<StorePlace> {
    let shown = |view: &&StoreEventView| {
        let event = &view.event;
        let listed = view.removed_at.is_none() && !event.cancelled && !view.is_past(now);
        event.coordinates.is_some() && (listed || Some(event.store_id) == focus_store)
    };
    let mut ordered: Vec<&StoreEventView> = views.iter().filter(shown).collect();
    ordered.sort_by(|a, b| {
        let key = |view: &StoreEventView| (view.event.store_id, view.event.starts_at.timestamp());
        key(a).cmp(&key(b))
    });
    let mut places: Vec<StorePlace> = Vec::new();
    for view in ordered {
        match places.last_mut() {
            Some(place) if place[0].event.store_id == view.event.store_id => {
                place.push(view.clone())
            }
            _ => places.push(vec![view.clone()]),
        }
    }
    places
}

/// A store pin's label: the store's name, cut short, and its next event's day.
pub fn store_label(place: &[StoreEventView]) -> String {
    let first = &place[0].event;
    let name = &first.store_name;
    let shown = if name.chars().count() > STORE_NAME_CHARS {
        let kept: String = name.chars().take(STORE_NAME_CHARS - 1).collect();
        format!("{}…", kept.trim_end())
    } else {
        name.clone()
    };
    let day = written(first.starts_at.date().into(), "day_month");
    format!("{shown} · {}", day.to_uppercase())
}

/// A store pin's tooltip line: the store, its next event's day and time, and how many events it has.
pub fn store_summary(place: &[StoreEventView]) -> String {
    let first = &place[0].event;
    let when = written(first.starts_at.datetime().into(), "day_month_time");
    let line = format!("{} · {}", first.store_name, when.to_uppercase());
    if place.len() == 1 {
        return line;
    }
    format!("{line} · {}", tn("count.events", count(place.len()), &[]))
}

/// A store event's day and time, as its panel heads it ("Saturday 10 October, 17:00").
pub fn event_day(event: &StoreEvent) -> String {
    written(event.starts_at.datetime().into(), "weekday_day_month_time")
}
