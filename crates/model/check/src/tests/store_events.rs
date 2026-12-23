/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:09.601688
+ Revised: 	2026/12/21 14:16:46.669430
*/

//! The store events use case (Python's `tests/application/test_store_events.py`, first part): searching around
//! home, storing quietly what merely came into range, alerting about what is new, changed, cancelled or gone, the
//! radius and what the last search covered.

use super::support::panic_of;
use super::world::World;
use crate::store_events::alerts::SearchRead;
use crate::store_events::{StoreParts, StoreWatch};
use bounty_board_alerts::{AlertKind, AlertText};
use bounty_board_core::clock::Clock;
use bounty_board_core::diff::Diff;
use bounty_board_core::events::FieldChange;
use bounty_board_core::failures::SourceError;
use bounty_board_core::geo::Coordinates;
use bounty_board_core::money::Money;
use bounty_board_i18n::Translator;
use bounty_board_settings::Settings;
use bounty_board_stores::StoreEvent;
use bounty_board_stores::testing::{FAR, TOWN, home, in_madrid, store_event};
use jiff::civil::{DateTime, date};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use std::collections::BTreeMap;

/// Listed on TCG+ long before any search: only came into range.
fn listed_early() -> Timestamp {
    "2026-09-01T00:00:00Z".parse().unwrap()
}

/// A world with the fakes' home set.
pub fn at_home() -> World {
    let w = World::new();
    w.update(|s| s.home = home());
    w
}

/// The fakes' store event `id`, changed by `change`.
pub fn event(id: i64, change: impl FnOnce(&mut StoreEvent)) -> StoreEvent {
    let mut event = store_event(id);
    change(&mut event);
    event
}

/// The fakes' store event `id`, at `place`.
pub fn placed(id: i64, store_id: i64, place: Coordinates) -> StoreEvent {
    event(id, |e| {
        e.store_id = store_id;
        e.coordinates = Some(place);
    })
}

/// The first search: stored without alerts.
pub fn first_sync(w: &World, events: &[StoreEvent]) {
    w.store_source.returns(events);
    assert!(w.stores.search().unwrap().alerts.is_empty());
}

fn kinds(w: &World) -> Vec<AlertKind> {
    w.stores
        .search()
        .unwrap()
        .alerts
        .iter()
        .map(|a| a.kind)
        .collect()
}

pub fn listed_ids(w: &World, radius: Option<i64>) -> Vec<i64> {
    w.board
        .store_events(radius)
        .unwrap()
        .iter()
        .map(|v| v.event.id)
        .collect()
}

#[test]
fn test_turned_off_does_not_search() {
    let w = at_home();
    w.update(|s| s.stores.enabled = false);
    assert_eq!(w.stores.search().unwrap().found, 0);
    assert!(w.store_source.searched().is_empty());
}

#[test]
fn test_without_home_does_not_search() {
    let w = World::new();
    assert_eq!(w.stores.search().unwrap().found, 0);
    assert!(w.store_source.searched().is_empty());
}

#[test]
fn test_searches_around_home_for_the_coming_weeks() {
    let w = at_home();
    w.stores.search().unwrap();
    let search = w.store_source.searched()[0];
    let home = home();
    assert_eq!(
        (Some(search.centre.latitude), Some(search.centre.longitude)),
        (home.latitude, home.longitude)
    );
    assert_eq!(search.radius_km, 25);
    assert_eq!(
        (search.first_day, search.last_day),
        (date(2026, 10, 4), date(2026, 12, 3))
    );
}

#[test]
fn test_search_failure_is_reported_and_nothing_changes() {
    let w = at_home();
    w.store_source.fails(SourceError::Unreachable(
        "api.bandai-tcg-plus.com: 403".to_owned(),
    ));
    let update = w.stores.search().unwrap();
    assert_eq!(update.problem_text(), super::support::STORE_DOWN);
    assert!(update.alerts.is_empty());
    assert!(w.board.store_events(None).unwrap().is_empty());
}

#[test]
fn test_first_search_stores_quietly_and_drops_far_events() {
    let w = at_home();
    w.store_source.returns(&[store_event(1), placed(2, 7, FAR)]);
    let update = w.stores.search().unwrap();
    assert!(update.alerts.is_empty() && update.found == 1);
    assert_eq!(listed_ids(&w, None), [1]);
}

#[test]
fn test_newly_listed_event_alerts_one_that_came_into_range_does_not() {
    let w = at_home();
    first_sync(&w, &[store_event(1)]);
    w.clock.advance(6.hours());
    let fresh = event(2, |e| e.listed_at = Some(w.clock.now() - 1.hour()));
    let old = event(3, |e| e.listed_at = Some(listed_early()));
    w.store_source.returns(&[store_event(1), fresh, old]);
    let found = w.stores.search().unwrap().alerts;
    assert_eq!(found.len(), 1);
    assert!(found[0].kind == AlertKind::NewStoreEvent && found[0].store_event_id == Some(2));
}

#[test]
fn test_unknown_listing_time_counts_as_new() {
    let w = at_home();
    first_sync(&w, &[store_event(1)]);
    w.store_source.returns(&[store_event(1), store_event(2)]);
    assert_eq!(kinds(&w), [AlertKind::NewStoreEvent]);
}

#[test]
fn test_only_favourites_and_events_within_the_alert_radius_alert() {
    let w = at_home();
    first_sync(&w, &[store_event(1)]);
    let (near, town, liked) = (store_event(2), placed(3, 30, TOWN), placed(4, 40, TOWN));
    w.update(|s| s.stores.favourite_stores = vec![40]);
    w.store_source.returns(&[store_event(1), near, town, liked]);
    let ids: Vec<Option<i64>> = w
        .stores
        .search()
        .unwrap()
        .alerts
        .iter()
        .map(|a| a.store_event_id)
        .collect();
    assert_eq!(ids, [Some(2), Some(4)]);
}

#[test]
fn test_only_the_store_event_types_picked_alert() {
    let w = at_home();
    first_sync(&w, &[store_event(1)]);
    w.update(|s| {
        s.stores.alert_kinds = vec!["Pre-release".to_owned()];
        s.stores.favourite_stores = vec![7];
    });
    let prerelease = event(3, |e| e.series = "OP-13 Pre-release Event".to_owned());
    w.store_source
        .returns(&[store_event(1), store_event(2), prerelease]);
    let ids: Vec<Option<i64>> = w
        .stores
        .search()
        .unwrap()
        .alerts
        .iter()
        .map(|a| a.store_event_id)
        .collect();
    assert_eq!(ids, [Some(3)]);
}

#[test]
fn test_store_event_types_turned_off_send_no_change_or_removal_alerts() {
    let w = at_home();
    first_sync(&w, &[store_event(1), store_event(2)]);
    w.update(|s| s.stores.alert_kinds = Vec::new());
    w.store_source
        .returns(&[event(1, |e| e.entry_fee = Some(Money::new(800, "EUR")))]);
    assert!(w.stores.search().unwrap().alerts.is_empty());
}

#[test]
fn test_new_store_event_alerts_can_be_turned_off() {
    let w = at_home();
    first_sync(&w, &[store_event(1)]);
    w.update(|s| s.alerts.new_store_events = false);
    w.store_source.returns(&[store_event(1), store_event(2)]);
    assert!(w.stores.search().unwrap().alerts.is_empty());
}

#[test]
fn test_changes_alert_and_follow_the_changes_switch() {
    let w = at_home();
    first_sync(&w, &[store_event(1)]);
    w.store_source
        .returns(&[event(1, |e| e.entry_fee = Some(Money::new(800, "EUR")))]);
    let alerts = w.stores.search().unwrap().alerts;
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].kind, AlertKind::StoreEventChanged);
    assert!(
        alerts[0].detail.contains("Entry fee: €5 → €8"),
        "{}",
        alerts[0].detail
    );
    w.update(|s| s.alerts.changes = false);
    w.store_source
        .returns(&[event(1, |e| e.entry_fee = Some(Money::new(900, "EUR")))]);
    assert!(w.stores.search().unwrap().alerts.is_empty());
}

#[test]
fn test_cancellation_follows_the_removals_switch() {
    let w = at_home();
    first_sync(&w, &[store_event(1), store_event(2)]);
    w.update(|s| s.alerts.changes = false);
    let cancelled = |id| event(id, |e| e.cancelled = true);
    w.store_source.returns(&[cancelled(1), store_event(2)]);
    assert_eq!(kinds(&w), [AlertKind::StoreEventCancelled]);
    w.update(|s| s.alerts.removals = false);
    w.store_source.returns(&[cancelled(1), cancelled(2)]);
    assert!(w.stores.search().unwrap().alerts.is_empty());
}

#[test]
fn test_an_upcoming_event_that_vanishes_is_removed() {
    let w = at_home();
    first_sync(&w, &[store_event(1), store_event(2)]);
    w.store_source.returns(&[store_event(1)]);
    let alerts = w.stores.search().unwrap().alerts;
    assert_eq!(alerts.len(), 1);
    assert!(alerts[0].kind == AlertKind::StoreEventRemoved && alerts[0].store_event_id == Some(2));
    let views = w.board.store_events(None).unwrap();
    let gone = views.iter().find(|v| v.event.id == 2).unwrap();
    assert!(gone.removed_at.is_some());
}

#[test]
fn test_a_started_event_that_vanishes_is_not_removed() {
    let w = at_home();
    first_sync(&w, &[store_event(1)]);
    w.clock
        .set(in_madrid(DateTime::constant(2026, 10, 10, 18, 0, 0, 0)).timestamp());
    w.store_source.returns(&[]);
    assert!(w.stores.search().unwrap().alerts.is_empty());
    assert!(w.board.store_events(None).unwrap()[0].removed_at.is_none());
}

#[test]
fn test_an_incomplete_search_removes_nothing_and_says_so() {
    let w = at_home();
    first_sync(&w, &[store_event(1), store_event(2)]);
    w.store_source.returns_cut_short(&[store_event(1)]);
    let update = w.stores.search().unwrap();
    assert!(
        update.alerts.is_empty() && update.problem_text().contains("too many results"),
        "{update:?}"
    );
}

#[test]
fn regression_an_incomplete_search_says_so_in_the_language_in_use() {
    // The problem was a fixed English sentence, shown as is in the header in every language.
    let w = at_home();
    first_sync(&w, &[store_event(1), store_event(2)]);
    w.store_source.returns_cut_short(&[store_event(1)]);
    let spanish: &'static Translator = Box::leak(Box::new(Translator::bundled()));
    spanish.choose("es");
    let stores = StoreWatch::new(
        w.uow.clone(),
        StoreParts {
            source: w.store_source.clone(),
            settings: w.settings.clone(),
            clock: std::sync::Arc::new(w.clock.clone()),
            entries: w.entries.clone(),
        },
    )
    .with_translator(spanish);
    let said = "Eventos de tienda: demasiados resultados, se omitieron algunos";
    assert_eq!(stores.search().unwrap().problem_text(), said);
}

#[test]
fn regression_a_registration_opening_is_the_same_moment_in_whatever_zone_it_comes() {
    // The opening's change line showed the wall time of the zone it arrived in while the alert showed this PC's
    // time, so the same moment in another zone read as a change. A `Timestamp` keeps no zone, so what is left to
    // prove is that the moment counts, not the digits it was written with, and that a real change is told on this
    // PC's clock (model/stores' tests hold the stored form to it).
    let opening = |text: &str| {
        let opens: Timestamp = text.parse().unwrap();
        (opens, event(1, |e| e.registration_opens_at = Some(opens)))
    };
    let w = at_home();
    let (opens, in_utc) = opening("2026-10-08T09:00:00Z");
    first_sync(&w, &[in_utc]);
    let (_, in_madrid) = opening("2026-10-08T11:00:00+02:00");
    w.store_source.returns(&[in_madrid]);
    assert!(w.stores.search().unwrap().alerts.is_empty());

    let (earlier, same_digits) = opening("2026-10-08T09:00:00+02:00");
    w.store_source.returns(&[same_digits]);
    let alerts = w.stores.search().unwrap().alerts;
    let [alert] = alerts.as_slice() else {
        panic!("one change: {alerts:?}");
    };
    assert_eq!(alert.kind, AlertKind::StoreEventChanged);
    let on_this_pc = |moment: Timestamp| {
        let local = moment.to_zoned_datetime(TimeZone::system());
        local.strftime("%a %d %b %Y %H:%M").to_string()
    };
    let line = AlertText::new(bounty_board_i18n::shared()).change_line(&FieldChange {
        field: "registration_opens_at".to_owned(),
        old: on_this_pc(opens),
        new: on_this_pc(earlier),
    });
    assert!(
        alert.detail.contains(&line),
        "{line} not in {}",
        alert.detail
    );
}

#[test]
fn test_toggle_favourite() {
    let w = at_home();
    assert!(w.stores.toggle_favourite(7).unwrap());
    assert_eq!(w.current().stores.favourite_stores, [7]);
    assert!(!w.stores.toggle_favourite(7).unwrap());
    assert!(w.current().stores.favourite_stores.is_empty());
}

#[test]
fn test_board_marks_favourites_and_measures_distance() {
    let w = at_home();
    first_sync(&w, &[store_event(1), placed(2, 30, TOWN)]);
    w.stores.toggle_favourite(30).unwrap();
    let views = w.board.store_events(None).unwrap();
    let view = |id: i64| views.iter().find(|v| v.event.id == id).unwrap();
    assert!(!view(1).favourite && view(2).favourite);
    assert!((view(1).distance_km.unwrap() - 1.3).abs() <= 0.1);
    assert!((view(2).distance_km.unwrap() - 22.0).abs() <= 1.0);
    let names = w.board.store_names().unwrap();
    let expected = [(7, "Dragon Cards"), (30, "Dragon Cards")].map(|(id, n)| (id, n.to_owned()));
    assert_eq!(names, expected.into());
}

#[test]
fn unit_a_search_logs_how_many_events_it_found_and_what_changed() {
    let w = at_home();
    first_sync(&w, &[store_event(1), store_event(2)]);
    let dearer = event(1, |e| e.entry_fee = Some(Money::new(800, "EUR")));
    w.store_source.returns(&[dearer, store_event(3)]);
    let (_, log) =
        bounty_board_core::log_capture::logs_at(tracing::Level::INFO, || w.stores.search());
    let said = "store events: 2 within 25 km of home (1 new, 1 changed, 1 gone)";
    assert!(log.contains(said), "{log}");
}

#[test]
fn unit_a_removed_event_that_was_never_stored_is_a_bug() {
    let (settings, stored) = (Settings::default(), BTreeMap::new());
    let diff = Diff {
        removed: vec![7],
        ..Diff::default()
    };
    let read = SearchRead {
        settings: &settings,
        origin: Coordinates::new(42.24, -8.72),
        previous_sync: None,
        stored: &stored,
        diff: &diff,
    };
    let said = panic_of(|| read.alerts(bounty_board_i18n::shared()));
    assert_eq!(
        said,
        "the removed store event 7 isn't among the stored ones"
    );
}
