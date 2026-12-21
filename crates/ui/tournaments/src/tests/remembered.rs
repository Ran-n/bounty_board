/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:10.861274
+ Revised: 	2026/12/21 02:15:10.861274
*/

//! What the tab remembers between runs: the ported Tournaments cases of `tests/ui/test_remembered_open_state.py` and
//! `test_views_state_and_map.py`.

use super::made_up::{World, seeded};
use super::opened::{
    cities, leave_search, read, restarted, search, show_players, tab, toggle_prizes, told,
};
use bounty_board_core::option_filter::Toggle;
use bounty_board_settings::{HomeLocation, SettingsRepository, ViewState};
use bounty_board_ui_shared::{fields::InputEvent, tab::Tab};
use gpui::TestAppContext;
use std::collections::BTreeSet;

fn ids(open: &BTreeSet<i64>) -> Vec<i64> {
    open.iter().copied().collect()
}

#[gpui::test]
fn regression_open_prizes_players_and_history_on_the_tournaments_tab_are_remembered(
    cx: &mut TestAppContext,
) {
    let world = World::new(seeded());
    let (tab, _, cx) = tab(&world, cx);
    tab.update(cx, |tab, cx| tab.toggle_history(1, cx));
    read(&tab, cx);
    toggle_prizes(&tab, 2, cx);
    show_players(&tab, (1, true), cx);
    let saved = world.settings.current().view.regionals.clone();
    assert_eq!(
        (saved.expanded, saved.prizes_open, saved.players_open),
        (vec![1], vec![2], vec![1])
    );
    let again = restarted(&world, cx);
    let (open, panels) = again.read_with(cx, |tab, _| (tab.open.clone(), tab.panels.clone()));
    let (prizes, players) = panels.read_with(cx, |panels, _| {
        (ids(panels.open_prizes()), ids(panels.open_players()))
    });
    assert_eq!(
        (ids(&open.history), prizes, players),
        (vec![1], vec![2], vec![1])
    );
}

#[gpui::test]
fn regression_open_cards_of_tournaments_that_are_gone_are_dropped_when_saving(
    cx: &mut TestAppContext,
) {
    let world = World::new(seeded());
    let (tab, _, cx) = tab(&world, cx);
    toggle_prizes(&tab, 1, cx);
    toggle_prizes(&tab, 9999, cx);
    assert_eq!(world.settings.current().view.regionals.prizes_open, [1]);
}

#[gpui::test]
fn test_a_tab_not_read_yet_keeps_what_was_saved(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    let (tab, _, cx) = tab(&world, cx);
    toggle_prizes(&tab, 1, cx);
    let fresh = restarted(&world, cx); // never read
    let mut view = ViewState::default();
    fresh.read_with(cx, |tab, _| tab.save_into(&mut view));
    assert_eq!(view.regionals.prizes_open, [1]);
}

#[gpui::test]
fn regression_the_distance_picked_is_kept_while_there_is_no_home(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    world
        .settings
        .update(&mut |settings| settings.view.regionals.max_distance_km = 500)
        .expect("saved");
    let (tab, _, cx) = tab(&world, cx);
    let filters = told(&tab, cx)["filters"].take();
    assert_eq!(
        (&filters["distance_enabled"], &filters["distance"]),
        (&false.into(), &500.into())
    );
    assert_eq!(
        cities(&tab, cx).len(),
        2,
        "and no distance filter applies without a home"
    );
    search(&tab, "x", cx);
    leave_search(&tab, InputEvent::Left, cx);
    assert_eq!(world.settings.current().view.regionals.max_distance_km, 500);
}

#[gpui::test]
fn test_regionals_filters_are_saved_and_restored(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    let (tab, _, cx) = tab(&world, cx);
    tab.update(cx, |tab, cx| {
        tab.change(|filters| filters.regions.toggle(Toggle::of("Oceania")), cx)
    });
    tab.update(cx, |tab, cx| {
        tab.change(|filters| filters.show_past = true, cx)
    });
    search(&tab, "sydney", cx);
    leave_search(&tab, InputEvent::Left, cx);
    let saved = world.settings.current().view.regionals.clone();
    assert_eq!(
        saved.regions,
        Some(vec!["Europe".to_owned(), "Oceania".to_owned()])
    );
    assert!(saved.show_past && saved.query == "sydney");
    let again = restarted(&world, cx);
    read(&again, cx);
    let filters = told(&again, cx)["filters"].take();
    assert_eq!(
        (&filters["query"], &filters["past"]),
        (&"sydney".into(), &true.into())
    );
    assert_eq!(cities(&again, cx), ["Sydney, Australia"]);
    assert_eq!(told(&again, cx)["count"], "1 of 3 tournaments");
}

#[gpui::test]
fn test_regionals_distance_filter_is_remembered_when_home_is_set(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    let vigo = HomeLocation {
        label: "Vigo".to_owned(),
        latitude: Some(42.24),
        longitude: Some(-8.72),
    };
    world
        .settings
        .update(&mut |settings| settings.home = vigo.clone())
        .expect("saved");
    let (tab, _, cx) = tab(&world, cx);
    assert_eq!(told(&tab, cx)["filters"]["distance_enabled"], true);
    tab.update(cx, |tab, cx| {
        tab.change(|filters| filters.distance = 500, cx)
    });
    assert_eq!(world.settings.current().view.regionals.max_distance_km, 500);
    let again = restarted(&world, cx);
    read(&again, cx);
    assert_eq!(told(&again, cx)["filters"]["distance"], 500);
}
