/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.983709
+ Revised: 	2026/12/21 02:55:59.134508
*/

//! The chips and the side panel: a venue's tournaments with their prizes, who is going and Register; and the list of a
//! shared pin's venues zooming can't split (`tests/ui/test_views_state_and_map.py`, `test_map_fixes.py`,
//! `test_going.py`, `test_types_players_prizes.py`).

use super::{
    demo::{SOON, ana_and_bo, bordeaux_at, located, seeded, with_cup},
    made_up::World,
    support::{
        SPAIN, act, opened, panel, pin_texts, pins, read, restarted, tab, tap, told, wait, zoom_map,
    },
};
use crate::actions::Chips;
use bounty_board_core::geo::Coordinates;
use bounty_board_map::{Ident, MAX_ZOOM};
use bounty_board_players::{Going, Player};
use bounty_board_settings::SettingsRepository;
use bounty_board_ui_shared::tab::MapTarget;
use gpui::TestAppContext;
use serde_json::{Value, json};

/// Where Python's region chip test looks: Porto and Bordeaux in sight.
const IBERIA: (f64, f64) = (43.0, -4.6);

/// Bordeaux's venue about 15 px from Porto's at the closest zoom: a different place (a 10 m grid), one spot.
const BESIDE_PORTO: Coordinates = Coordinates {
    latitude: 41.150_06,
    longitude: -8.61,
};

fn tournament_part<'a>(shown: &'a Value, part: &str) -> &'a Value {
    &shown["tournaments"][0][part]
}

#[gpui::test]
fn test_map_panel_opens_expands_prizes_and_closes(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(located(seeded()), Vec::new()), cx);
    zoom_map(&tab, 6.0, SPAIN, cx);
    tap(&tab, "Porto", cx);
    assert_eq!(panel(&tab, cx)["kind"], "tournament");
    let panels = tab.read_with(cx, |tab, _| tab.panels.clone());
    panels.update(cx, |panels, cx| panels.toggle_prizes(SOON, cx));
    cx.run_until_parked();
    let shown = panel(&tab, cx);
    let prizes = tournament_part(&shown, "prizes").as_array().expect("open");
    assert!(prizes.contains(&json!("Promotion Playmat x1")));
    act(&tab, cx, |tab, cx| tab.select(None, cx)); // the panel's close button
    assert_eq!(panel(&tab, cx), Value::Null);
}

#[gpui::test]
fn test_map_panel_marks_who_is_going_from_the_strip(cx: &mut TestAppContext) {
    let world = World::new(located(seeded()), Vec::new());
    world.data.with(|model| model.players = ana_and_bo());
    let (tab, cx) = opened(&world, cx);
    let over = MapTarget::Tournament {
        id: SOON,
        located: true,
        address: String::new(),
    };
    tab.update(cx, |tab, cx| tab.focus(&over, cx));
    read(&tab, cx);
    let shown = panel(&tab, cx);
    assert_eq!(
        (
            tournament_part(&shown, "going"),
            tournament_part(&shown, "strip")
        ),
        (&Value::Null, &Value::Null)
    );
    let panels = tab.read_with(cx, |tab, _| tab.panels.clone());
    panels.update(cx, |panels, cx| panels.show_players(SOON, cx));
    panels.update(cx, |panels, cx| panels.set_going((SOON, 3), Going::Yes, cx));
    assert_eq!(
        tournament_part(&panel(&tab, cx), "going"),
        "ana_op",
        "shown at once"
    );
    wait("the choice written", cx, |_| {
        world.data.with(|model| !model.going.is_empty())
    });
    wait("the tournaments read again", cx, |cx| {
        tab.read_with(cx, |tab, _| tab.views[0].going.contains(&3))
    });
    assert_eq!(tournament_part(&panel(&tab, cx), "going"), "ana_op");
    assert_eq!(
        world.data.with(|model| model.going.clone()),
        [(SOON, 3, Going::Yes)]
    );
    let soon = world.data.with(|model| model.views[0].going.clone());
    assert_eq!(soon.into_iter().collect::<Vec<_>>(), [3]);
}

#[gpui::test]
fn test_closing_the_players_strip_on_the_map_panel_remembers_it_closed(cx: &mut TestAppContext) {
    let world = World::new(located(seeded()), Vec::new());
    let (tab, cx) = tab(&world, cx);
    let panels = tab.read_with(cx, |tab, _| tab.panels.clone());
    panels.update(cx, |panels, cx| panels.show_players(SOON, cx));
    cx.run_until_parked();
    assert_eq!(world.settings.current().view.map.players_open, [SOON]);
    panels.update(cx, |panels, cx| panels.hide_players(SOON, cx));
    cx.run_until_parked();
    assert!(world.settings.current().view.map.players_open.is_empty());
}

#[gpui::test]
fn test_map_panel_register_shows_players(cx: &mut TestAppContext) {
    let world = World::new(with_cup(), Vec::new());
    world.data.with(|model| {
        model.players = vec![Player {
            id: Some(1),
            ..Player::default()
        }]
    });
    let (tab, cx) = tab(&world, cx);
    tap(&tab, "Porto", cx);
    let link = tab.read_with(cx, |tab, _| tab.views[0].regional.link.clone());
    act(&tab, cx, |tab, cx| tab.register(SOON, &link, cx));
    let shown = panel(&tab, cx);
    assert_eq!(tournament_part(&shown, "strip"), &json!(["Unnamed player"]));
    wait("the registration page", cx, |cx| cx.opened_url().is_some());
    assert_eq!(
        cx.opened_url(),
        Some(link),
        "the registration page is opened too"
    );
}

#[gpui::test]
fn regression_venues_on_one_spot_list_in_the_panel_instead_of_a_zoom_that_changes_nothing(
    cx: &mut TestAppContext,
) {
    let (tab, cx) = tab(&World::new(bordeaux_at(BESIDE_PORTO), Vec::new()), cx);
    zoom_map(&tab, MAX_ZOOM, (41.15, -8.61), cx);
    let before = told(&tab, cx)["camera"].clone();
    tap(&tab, "Porto", cx);
    assert_eq!(told(&tab, cx)["camera"], before, "no zoom");
    let shown = panel(&tab, cx);
    assert_eq!(shown["title"], "2 venues at this spot");
    assert_eq!(
        shown["rows"],
        json!(["Porto · Regional · 10 OCT", "Bordeaux · Regional · 07 NOV"])
    );
    act(&tab, cx, |tab, cx| tab.select(Some(Ident::Event(2)), cx)); // each row opens that venue's own panel
    assert_eq!(
        tournament_part(&panel(&tab, cx), "venue"),
        "Bordeaux, France"
    );
    assert_eq!(
        tab.read_with(cx, |tab, _| tab.choices.chooser.clone()),
        None
    );
}

#[gpui::test]
fn test_the_chooser_closes_inline_and_vanishes_with_its_venues(cx: &mut TestAppContext) {
    let world = World::new(bordeaux_at(BESIDE_PORTO), Vec::new());
    let (tab, cx) = tab(&world, cx);
    zoom_map(&tab, MAX_ZOOM, (41.15, -8.61), cx);
    tap(&tab, "Porto", cx);
    act(&tab, cx, |tab, cx| tab.close_chooser(cx));
    assert_eq!(
        (
            panel(&tab, cx),
            tab.read_with(cx, |tab, _| tab.choices.chooser.clone())
        ),
        (Value::Null, None)
    );
    tab.update(cx, |tab, _| {
        tab.choices.chooser = Some(vec![Ident::Event(10_000), Ident::Event(10_001)])
    }); // gone since
    read(&tab, cx);
    assert_eq!(
        (
            panel(&tab, cx),
            tab.read_with(cx, |tab, _| tab.choices.chooser.clone())
        ),
        (Value::Null, None)
    );
}

#[gpui::test]
fn regression_venues_too_close_for_the_closest_zoom_list_in_the_panel(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(bordeaux_at(BESIDE_PORTO), Vec::new()), cx);
    zoom_map(&tab, 5.0, (41.15, -8.61), cx);
    tap(&tab, "Porto", cx);
    assert_eq!(told(&tab, cx)["camera"][2], 5.0, "no zoom");
    assert_eq!(panel(&tab, cx)["title"], "2 venues at this spot");
}

#[gpui::test]
fn test_map_type_chips_filter_pins(cx: &mut TestAppContext) {
    let world = World::new(with_cup(), Vec::new());
    let (tab, cx) = tab(&world, cx);
    assert_eq!(pins(&tab, cx).len(), 2);
    act(&tab, cx, |tab, cx| tab.toggle(Chips::Types, "Regional", cx));
    assert_eq!(pins(&tab, cx).len(), 1);
    assert_eq!(
        world.settings.current().view.map.types,
        Some(vec!["Treasure Cup".to_owned()])
    );
}

#[gpui::test]
fn test_map_region_chips_are_saved_and_restored(cx: &mut TestAppContext) {
    let world = World::new(located(seeded()), Vec::new());
    let (tab, cx) = tab(&world, cx);
    zoom_map(&tab, 6.0, IBERIA, cx);
    act(&tab, cx, |tab, cx| {
        tab.toggle(Chips::Regions, "Oceania", cx)
    });
    assert_eq!(
        world.settings.current().view.map.regions,
        Some(vec!["Europe".to_owned()])
    );
    let europe = ["Bordeaux · 07 NOV", "Porto · 10 OCT"];
    assert_eq!(pin_texts(&tab, cx), europe);
    let again = restarted(&world, cx);
    read(&again, cx);
    zoom_map(&again, 6.0, IBERIA, cx);
    assert_eq!(pin_texts(&again, cx), europe);
    act(&again, cx, |tab, cx| {
        tab.toggle(Chips::Regions, "Oceania", cx)
    });
    assert_eq!(
        world.settings.current().view.map.regions,
        None,
        "every region again"
    );
}

#[gpui::test]
fn test_map_all_chip_clears_and_restores_every_region(cx: &mut TestAppContext) {
    let world = World::new(located(seeded()), Vec::new());
    let (tab, cx) = tab(&world, cx);
    zoom_map(&tab, 6.0, SPAIN, cx);
    act(&tab, cx, |tab, cx| tab.toggle(Chips::Regions, "*", cx));
    assert!(pins(&tab, cx).is_empty());
    assert_eq!(world.settings.current().view.map.regions, Some(Vec::new()));
    act(&tab, cx, |tab, cx| tab.toggle(Chips::Regions, "*", cx));
    assert_eq!(pins(&tab, cx).len(), 3);
}
