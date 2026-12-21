/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:02:58.059410
+ Revised: 	2026/12/21 02:02:58.059410
*/

//! The venues on the map, the stores' places and the words of their pins (`tests/ui/test_map_stores.py`'s pure cases
//! and what `tests/ui/test_views_state_and_map.py` asks of the tooltips).

use super::made_up::{PORTO, english, held, listed, now, seeded, stocked, today, tournament};
use crate::{
    Entry, Ident, Marks, PinRole, VenueWithoutCoordinates, entries,
    store_places::{event_day, store_label, store_places, store_summary},
    venues::{day, plain, role, summary, town, written},
};
use bounty_board_core::{
    log_capture::logs_at,
    money::{Money, TicketPrice},
    testing::start,
};
use bounty_board_i18n::Moment;
use bounty_board_stores::StoreEvent;

fn marks() -> Marks {
    Marks {
        today: today(),
        remind_days: 14,
        selected: None,
        selected_store: None,
    }
}

#[test]
fn test_store_places_group_upcoming_located_events_by_store() {
    let views = stocked();
    let places = store_places(&views, now(), None);
    let ids: Vec<Vec<i64>> = places
        .iter()
        .map(|place| place.iter().map(|view| view.event.id).collect())
        .collect();
    assert_eq!(
        ids,
        [vec![1, 2], vec![4]],
        "cancelled and unlocated left out"
    );
    let focused = store_places(&views, now(), Some(7));
    let ids: Vec<i64> = focused[0].iter().map(|view| view.event.id).collect();
    assert_eq!(ids, [1, 3, 2], "the focused store shows everything");
}

#[test]
fn test_a_long_store_name_is_cut_on_the_label_but_whole_in_the_tooltip() {
    english();
    let views = stocked();
    let [dragon, _] = <[_; 2]>::try_from(store_places(&views, now(), None)).expect("two stores");
    let long: Vec<_> = dragon
        .iter()
        .map(|view| {
            let event = StoreEvent {
                store_name: "The Very Long Name Card Shop".to_owned(),
                ..view.event.clone()
            };
            listed(event)
        })
        .collect();
    assert_eq!(store_label(&long), "The Very Long Name… · 10 OCT");
    assert!(store_summary(&long).starts_with("The Very Long Name Card Shop · "));
    assert_eq!(store_label(&dragon), "Dragon Cards · 10 OCT");
}

#[test]
fn unit_a_store_pin_says_its_next_day_and_time_and_how_many_events() {
    english();
    let places = store_places(&stocked(), now(), None);
    assert_eq!(
        store_summary(&places[0]),
        "Dragon Cards · 10 OCT 17:00 · 2 events"
    );
    assert_eq!(store_summary(&places[1]), "Hobby Port · 10 OCT 17:00");
    assert_eq!(event_day(&places[0][0].event), "Sat 10 Oct · 17:00");
}

#[test]
fn unit_every_venue_is_an_entry_tournaments_first() {
    english();
    let views = seeded();
    let places: Vec<_> = views.iter().map(|view| vec![view.clone()]).collect();
    let stores = store_places(&stocked(), now(), None);
    let marks = Marks {
        selected: Some(2),
        selected_store: Some(30),
        ..marks()
    };
    let all = entries(&places, &stores, &marks).expect("every venue located");
    let idents: Vec<Ident> = all.iter().map(|entry| entry.ident).collect();
    let expected = [
        Ident::Event(1),
        Ident::Event(2),
        Ident::Event(3),
        Ident::Store(7),
        Ident::Store(30),
    ];
    assert_eq!(idents, expected);
    let porto: &Entry = &all[0];
    assert_eq!(
        (porto.label.as_str(), porto.role, porto.events),
        ("Porto · 10 OCT", PinRole::Soon, 1)
    );
    assert_eq!(porto.coordinates, PORTO);
    assert_eq!(
        all[1].role,
        PinRole::Accent,
        "seven weeks off: further than the reminder"
    );
    assert!(!porto.selected && all[1].selected && all[4].selected && !all[3].selected);
    assert_eq!(
        (all[3].role, all[3].events, all[3].is_store()),
        (PinRole::Info, 2, true)
    );
    assert_eq!(all[3].label, "Dragon Cards · 10 OCT");
}

#[test]
fn unit_a_venue_without_coordinates_never_reaches_the_map() {
    let mut views = seeded();
    views[0].coordinates = None;
    let places = vec![views];
    assert_eq!(
        entries(&places, &[], &marks()),
        Err(VenueWithoutCoordinates)
    );
}

#[test]
fn unit_a_tournament_s_colour_follows_how_soon_it_is() {
    let views = seeded();
    assert_eq!(role(&views[0], today(), 14), PinRole::Soon);
    assert_eq!(role(&views[0], today(), 3), PinRole::Accent);
    let past = tournament(
        9,
        held("Past", "August 15-16, 2026", "Porto, Portugal"),
        Some(PORTO),
    );
    assert_eq!(role(&past, today(), 14), PinRole::Removed);
    let undated = tournament(9, held("Some day", "TBA", "Porto, Portugal"), Some(PORTO));
    assert_eq!(role(&undated, today(), 14), PinRole::Accent);
}

#[test]
fn unit_a_tournament_pin_says_its_town_day_types_and_price() {
    english();
    let mut views = seeded();
    assert_eq!(town(&views[2]), "Sydney");
    let undated = tournament(9, held("Some day", "TBA", "Elx"), Some(PORTO));
    assert_eq!(
        (town(&undated), day(&undated)),
        ("Elx".to_owned(), "TBA".to_owned())
    );
    assert_eq!(summary(&views[..1]), "Porto · Regional · 10 OCT");
    views[0].price = Some(TicketPrice {
        money: Some(Money::new(3800, "EUR")),
        checked_at: start(),
    });
    assert_eq!(summary(&views[..1]), "Porto · Regional · 10 OCT · €38");
    let mut side = views[1].clone();
    side.tournament = "Extra Grand Battle".to_owned();
    let mut again = views[0].clone();
    again.tournament = "Extra Grand Battle".to_owned();
    let place = [views[0].clone(), side, again];
    assert_eq!(
        summary(&place),
        "Porto · Regional and EGB · 10 OCT · 3 events"
    );
}

#[test]
fn unit_a_day_a_language_can_t_write_is_shown_plain_and_logged() {
    let (shown, log) = logs_at(tracing::Level::ERROR, || {
        written(Moment::Date(today()), "day_month_time")
    });
    assert_eq!(shown, "2026-10-04");
    assert!(log.contains("day_month_time"), "{log}");
    let at = today().at(17, 0, 0, 0);
    assert_eq!(plain(Moment::DateTime(at)), "2026-10-04T17:00:00");
}
