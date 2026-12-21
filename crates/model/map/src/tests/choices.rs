/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:02:58.128635
+ Revised: 	2026/12/21 04:15:44.918256
*/

//! The Map tab's choices: kept between runs, what they leave on the map, and what they let go of.

use super::made_up::{DRAGON, PORTO, SYDNEY, english, now, seeded, stocked, today};
use crate::{Camera, Ident, MapChoices, Read, Shown};
use bounty_board_core::option_filter::Toggle;
use bounty_board_settings::view_state::MapFilters;

fn read<'a>(
    views: &'a [bounty_board_check::RegionalView],
    stores: Option<&'a [bounty_board_check::StoreEventView]>,
) -> Read<'a> {
    Read {
        views,
        store_views: stores,
        today: today(),
        now: now(),
    }
}

/// The choices with every option of `views` offered.
fn offered(saved: &MapFilters) -> MapChoices {
    let mut choices = MapChoices::from_saved(saved);
    choices.types.set_options(vec!["Regional".to_owned()]);
    choices
        .regions
        .set_options(vec!["Europe".to_owned(), "Oceania".to_owned()]);
    choices
}

#[test]
fn unit_the_choices_are_kept_between_runs() {
    let saved = MapFilters {
        regions: Some(vec!["Europe".to_owned()]),
        stores: true,
        center_latitude: Some(41.0),
        center_longitude: Some(-8.0),
        zoom: Some(7.5),
        selected: Some(1),
        shared_events: vec![1, 2],
        shared_stores: vec![7],
        ..MapFilters::default()
    };
    let choices = offered(&saved);
    let expected = Some(vec![Ident::Event(1), Ident::Event(2), Ident::Store(7)]);
    assert_eq!(choices.chooser, expected);
    assert_eq!(choices.camera, Camera::saved(&saved));
    assert!(choices.stores && choices.stores_wanted() && !choices.picking && !choices.move_pending);
    let mut again = MapFilters::default();
    choices.save_into(&mut again);
    assert_eq!(again, saved);
    assert_eq!(MapChoices::from_saved(&MapFilters::default()).chooser, None);
}

#[test]
fn unit_a_focus_selects_its_venue_and_holds_until_a_chip_changes() {
    let mut choices = offered(&MapFilters::default());
    choices.focus_on(Ident::Store(7));
    assert_eq!((choices.selected, choices.selected_store), (None, Some(7)));
    assert!(
        choices.move_pending && choices.stores_wanted(),
        "a store in focus is read with the store events"
    );
    choices.focus_on(Ident::Event(3));
    assert_eq!((choices.selected, choices.selected_store), (Some(3), None));
    assert!(!choices.stores_wanted());
    choices.filters_changed();
    assert_eq!(choices.focus, None);
    choices.chooser = Some(vec![Ident::Event(1)]);
    choices.select(Some(Ident::Store(30)));
    assert_eq!(
        (
            choices.selected,
            choices.selected_store,
            choices.chooser.as_ref()
        ),
        (None, Some(30), None)
    );
    choices.select(Some(Ident::Event(2)));
    assert_eq!((choices.selected, choices.selected_store), (Some(2), None));
    choices.select(None);
    assert_eq!((choices.selected, choices.selected_store), (None, None));
}

#[test]
fn unit_the_chips_pick_the_tournaments_and_the_focus_one_more() {
    english();
    let views = seeded();
    let mut choices = offered(&MapFilters::default());
    let shown = choices.shown(&read(&views, None));
    assert_eq!(
        (shown.places.len(), shown.upcoming, shown.located()),
        (3, 3, 3)
    );
    choices.regions.toggle(Toggle::of("Oceania"));
    choices.focus_on(Ident::Event(3));
    let shown = choices.shown(&read(&views, None));
    assert_eq!(
        shown.places.len(),
        3,
        "Sydney is in focus, whatever the chips say"
    );
    assert_eq!(choices.focus_point(&shown), Some(SYDNEY));
    choices.filters_changed();
    assert_eq!(choices.shown(&read(&views, None)).places.len(), 2);
    choices.types.toggle(Toggle::All);
    let shown = choices.shown(&read(&views, None));
    assert_eq!(
        (shown.places.len(), shown.upcoming),
        (0, 0),
        "no type: nothing"
    );
    assert_eq!(choices.focus_point(&shown), None);
}

#[test]
fn unit_store_events_show_with_the_chip_or_their_store_in_focus() {
    english();
    let (views, stores) = (seeded(), stocked());
    let mut choices = offered(&MapFilters::default());
    let shown = choices.shown(&read(&views, Some(&stores)));
    assert!(shown.stores.is_empty() && !shown.stores_on);
    choices.focus_on(Ident::Store(7));
    let shown = choices.shown(&read(&views, Some(&stores)));
    assert_eq!(shown.stores.len(), 1);
    assert_eq!(
        shown.stores[0].len(),
        3,
        "the focused store shows everything"
    );
    assert_eq!(choices.focus_point(&shown), Some(DRAGON));
    assert!(
        shown.has(Ident::Store(7)) && !shown.has(Ident::Store(30)) && shown.has(Ident::Event(1))
    );
    choices.filters_changed();
    choices.stores = true;
    let shown = choices.shown(&read(&views, Some(&stores)));
    assert_eq!((shown.stores.len(), shown.store_events()), (2, 3));
    assert_eq!(
        shown.status(),
        "3 upcoming tournaments on the map · 3 store events at 2 stores"
    );
}

#[test]
fn unit_the_line_over_the_map_counts_what_is_not_located_yet() {
    english();
    let mut views = seeded();
    views[0].coordinates = None;
    let shown = offered(&MapFilters::default()).shown(&read(&views, None));
    assert_eq!(shown.missing(), 1);
    let expected =
        "2 upcoming tournaments on the map · 1 not located yet (looked up in the background)";
    assert_eq!(shown.status(), expected);
    assert_eq!(
        Shown::default().status(),
        "0 upcoming tournaments on the map"
    );
}

#[test]
fn unit_what_is_gone_lets_go_of_its_panel_and_list() {
    let (views, stores) = (seeded(), stocked());
    let mut choices = offered(&MapFilters {
        stores: true,
        ..MapFilters::default()
    });
    let shown = choices.shown(&read(&views, Some(&stores)));
    choices.chooser = Some(vec![Ident::Event(1), Ident::Store(7), Ident::Event(99)]);
    choices.selected_store = Some(99);
    choices.settle(&shown);
    assert!(
        choices.chooser.is_some() && choices.selected_store == Some(99),
        "a list of two or more holds"
    );
    choices.chooser = Some(vec![Ident::Event(1), Ident::Event(99)]);
    choices.settle(&shown);
    assert_eq!(
        (choices.chooser.as_ref(), choices.selected_store),
        (None, None)
    );
    choices.select(Some(Ident::Store(30)));
    choices.settle(&shown);
    assert_eq!(
        choices.selected_store,
        Some(30),
        "a store on the map keeps its panel"
    );
    choices.select(Some(Ident::Event(1)));
    choices.settle(&shown);
    assert_eq!(choices.selected, Some(1));
    choices.select(Some(Ident::Event(9999)));
    choices.settle(&shown);
    assert_eq!(choices.selected, None);
    assert_eq!(
        shown.place_of(1).map(|place| place[0].coordinates),
        Some(Some(PORTO))
    );
}

const REAL: crate::Size = crate::Size {
    width: 1400.0,
    height: 300.0,
};

#[test]
fn unit_an_unmoved_camera_frames_every_pin_once_and_stays() {
    let (points, guess) = (vec![PORTO, SYDNEY], crate::GUESS_VIEW);
    let mut choices = MapChoices::from_saved(&MapFilters::default());
    assert_eq!(
        choices.camera_now(|| points.clone(), guess),
        Camera::framing(&points, guess),
        "not shown yet: what there is, framed"
    );
    choices.resized(REAL);
    assert_eq!(choices.framed, None, "no framing yet, none to fit");
    choices.frame_once(points.clone(), guess);
    choices.frame_once(vec![PORTO], guess);
    assert_eq!(
        choices.camera_now(|| vec![PORTO], guess),
        Camera::framing(&points, guess),
        "new pins leave the first framing where it is"
    );
    let mut saved = MapFilters::default();
    choices.save_into(&mut saved);
    assert_eq!(saved.zoom, None, "a framing is not saved: only a move is");
    let mut remembered = MapChoices::from_saved(&MapFilters {
        center_latitude: Some(41.0),
        center_longitude: Some(-8.0),
        zoom: Some(7.5),
        ..MapFilters::default()
    });
    remembered.frame_once(points, guess);
    assert_eq!(remembered.framed, None, "a saved camera frames nothing");
}

#[test]
fn unit_a_new_size_frames_the_first_pins_again_unless_the_camera_moved() {
    let (points, guess) = (vec![PORTO, SYDNEY], crate::GUESS_VIEW);
    let mut choices = MapChoices::from_saved(&MapFilters::default());
    choices.frame_once(points.clone(), guess);
    choices.resized(REAL);
    let fitted = Camera::framing(&points, REAL);
    assert_eq!(
        choices.camera_now(Vec::new, guess),
        fitted,
        "a new size frames the same pins"
    );
    assert_ne!(fitted, Camera::framing(&points, guess));
    let moved = Camera::new(SYDNEY, 9.0);
    choices.camera = Some(moved);
    choices.resized(guess);
    assert_eq!(choices.camera_now(Vec::new, guess), moved);
    assert_eq!(
        choices.framed.map(|framing| framing.camera),
        Some(fitted),
        "a moved camera's new sizes frame nothing"
    );
}
