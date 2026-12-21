/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:10.407282
+ Revised: 	2026/12/21 02:15:10.407282
*/

//! What the tab lists by: the ported Tournaments cases of `tests/ui/test_views.py`, `test_views_state_and_map.py`,
//! `test_types_players_prizes.py` and `test_ui_fixes.py`.

use super::made_up::{World, seeded, with_cup};
use super::opened::{card, cities, restarted, search, shown, tab, told};
use bounty_board_core::{
    money::{Money, TicketPrice},
    option_filter::Toggle,
    testing::start,
};
use bounty_board_settings::{LoadProblem, SettingsRepository};
use gpui::{Entity, TestAppContext, VisualTestContext};
use serde_json::json;

fn toggle_region(tab: &Entity<crate::TournamentsTab>, region: &str, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| {
        tab.change(|filters| filters.regions.toggle(Toggle::of(region)), cx)
    });
}

#[gpui::test]
fn test_regionals_list_filters_and_chips(cx: &mut TestAppContext) {
    let (tab, _, cx) = tab(&World::new(seeded()), cx);
    assert_eq!(cities(&tab, cx), ["Porto, Portugal", "Bordeaux, France"]);
    assert_eq!(told(&tab, cx)["count"], "2 of 3 tournaments");
    toggle_region(&tab, "Oceania", cx);
    assert!(cities(&tab, cx).contains(&"Sydney, Australia".to_owned()));
    search(&tab, "bordeaux", cx);
    assert_eq!(cities(&tab, cx), ["Bordeaux, France"]);
    assert_eq!(told(&tab, cx)["count"], "1 of 3 tournaments");
}

#[gpui::test]
fn test_regionals_distance_filter_disabled_without_home(cx: &mut TestAppContext) {
    let (tab, _, cx) = tab(&World::new(seeded()), cx);
    let filters = told(&tab, cx)["filters"].take();
    assert_eq!(filters["distance_enabled"], false);
    let hint = filters["distance_hint"].as_str().unwrap_or_default();
    assert!(hint.contains("home location"), "{hint}");
}

#[gpui::test]
fn test_the_all_chip_selects_every_region_then_clears_them(cx: &mut TestAppContext) {
    let (tab, _, cx) = tab(&World::new(seeded()), cx);
    let regions = |cx: &mut VisualTestContext| told(&tab, cx)["filters"]["regions"].take();
    assert_eq!(regions(cx), json!({"Europe": true, "Oceania": false}));
    toggle_region(&tab, "*", cx);
    assert_eq!(regions(cx), json!({"Europe": true, "Oceania": true}));
    toggle_region(&tab, "*", cx);
    assert_eq!(regions(cx), json!({"Europe": false, "Oceania": false}));
    assert_eq!(
        told(&tab, cx)["nothing"],
        "No tournaments match these filters."
    );
}

#[gpui::test]
fn test_price_badge_shows_only_a_known_price_and_where_it_came_from(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    let (tab, _, cx) = tab(&world, cx);
    let badges = card(&tab, 1, cx)["badges"].take();
    assert!(
        !badges
            .as_array()
            .into_iter()
            .flatten()
            .any(|badge| badge.as_str().is_some_and(|b| b.ends_with(" entry")))
    );
    let mut priced = seeded();
    priced[0].price = Some(TicketPrice {
        money: Some(Money::new(4000, "EUR")),
        checked_at: start(),
    });
    world.data.returns(priced);
    super::opened::read(&tab, cx);
    let badges = card(&tab, 1, cx)["badges"].take();
    assert!(
        badges
            .as_array()
            .into_iter()
            .flatten()
            .any(|badge| badge == "€40 entry"),
        "{badges}"
    );
}

#[gpui::test]
fn test_tournaments_type_chips_filter_and_are_remembered(cx: &mut TestAppContext) {
    let world = World::new(with_cup());
    let (tab, _, cx) = tab(&world, cx);
    assert!(cities(&tab, cx).contains(&"Vigo, Spain".to_owned()));
    assert!(
        card(&tab, 2, cx)["badges"]
            .as_array()
            .is_some_and(|badges| badges.contains(&json!("TREASURE CUP")))
    );
    tab.update(cx, |tab, cx| {
        tab.change(
            |filters| filters.types.toggle(Toggle::of("Treasure Cup")),
            cx,
        )
    });
    assert!(!cities(&tab, cx).contains(&"Vigo, Spain".to_owned()));
    assert_eq!(
        world.settings.current().view.regionals.types,
        Some(vec!["Regional".to_owned()])
    );
    let again = restarted(&world, cx);
    super::opened::read(&again, cx);
    assert_eq!(cities(&again, cx), ["Porto, Portugal"]);
}

#[gpui::test]
fn regression_a_tab_filter_that_cannot_be_saved_is_shown_not_raised(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    let (tab, _, cx) = tab(&world, cx);
    *world.settings.problem.lock().expect("the problem") = Some(LoadProblem::Locked);
    toggle_region(&tab, "Oceania", cx);
    assert!(
        shown(cx)
            .iter()
            .any(|text| text.starts_with("Could not save the setting:"))
    );
    assert_eq!(
        told(&tab, cx)["filters"]["regions"]["Oceania"],
        false,
        "the chip is put back"
    );
}
