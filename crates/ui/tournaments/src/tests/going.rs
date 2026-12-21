/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:10.326811
+ Revised: 	2026/12/21 04:09:13.171495
*/

//! Who's going: the read-only line on the cards (only when someone is going), marking players in the strip "Who's
//! going" opens, and the tab's filter by who is going, remembered between runs. The ported Tournaments cases of
//! `tests/ui/test_going.py`.

use super::made_up::{World, ana_and_bo, seeded};
use super::opened::{card, cities, read, restarted, set_going, settle, show_players, tab, told};
use bounty_board_core::option_filter::Toggle;
use bounty_board_players::{Going, Player};
use bounty_board_settings::{SettingsRepository, view_state::GOING_ANYONE};
use gpui::{Entity, TestAppContext, VisualTestContext};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

fn show_everything(tab: &Entity<crate::TournamentsTab>, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| {
        tab.change(|filters| filters.regions.toggle(Toggle::All), cx)
    });
}

fn pick_going(tab: &Entity<crate::TournamentsTab>, key: &str, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| {
        tab.change(|filters| filters.going.pick(key), cx)
    });
}

#[gpui::test]
fn test_cards_have_no_going_line_without_players(cx: &mut TestAppContext) {
    let (tab, _, cx) = tab(&World::new(seeded()), cx);
    for id in [1, 2] {
        let shown = card(&tab, id, cx);
        assert_eq!(
            (&shown["going"], &shown["players"]),
            (&Value::Null, &json!(false))
        );
    }
}

#[gpui::test]
fn test_cards_stay_short_while_nobody_is_going(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    world.data.players_are(ana_and_bo());
    let (tab, _, cx) = tab(&world, cx);
    let soon = card(&tab, 1, cx);
    assert_eq!(
        (&soon["going"], &soon["players"]),
        (&Value::Null, &json!(false))
    );
}

#[gpui::test]
fn test_many_players_add_nothing_to_a_card_until_they_go(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    let many = (0..40).map(|at| Player {
        id: Some(100 + at),
        username: format!("p{at}"),
        ..Player::default()
    });
    world.data.players_are(many.collect());
    let (tab, _, cx) = tab(&world, cx);
    assert_eq!(card(&tab, 1, cx)["going"], Value::Null);
    set_going(&tab, (1, 107), Going::Yes, cx);
    assert_eq!(card(&tab, 1, cx)["going"], "p7");
}

#[gpui::test]
fn test_marking_in_the_strip_shows_the_going_line_and_unmarking_hides_it(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    world.data.players_are(ana_and_bo());
    let (tab, _, cx) = tab(&world, cx);
    show_players(&tab, (1, true), cx);
    set_going(&tab, (1, 2), Going::Yes, cx);
    set_going(&tab, (1, 1), Going::Yes, cx);
    assert_eq!(world.data.going(), [(1, 1), (1, 2)].into());
    assert_eq!(
        card(&tab, 1, cx)["going"],
        "ana_op, Bo",
        "in saved order, by handle"
    );
    let soon = card(&tab, 1, cx);
    assert_eq!(soon["players"], true, "the strip stays open");
    // its hint and its picked look, drawn: `clicked::rendered_marking_in_the_strip_…`
    assert_eq!(
        soon["strip"],
        json!({"ana_op": true, "Bo": true}),
        "ana_op's chip is picked"
    );
    assert_eq!(
        card(&tab, 2, cx)["going"],
        Value::Null,
        "only that tournament"
    );
    set_going(&tab, (1, 1), Going::No, cx);
    set_going(&tab, (1, 2), Going::No, cx);
    let soon = card(&tab, 1, cx);
    assert_eq!(soon["going"], Value::Null);
    assert_eq!(soon["strip"], json!({"ana_op": false, "Bo": false}));
    assert!(world.data.going().is_empty());
}

/// Once the write is done and until the tournaments read again are shown, the card keeps the choice: its going line and
/// picked chip never go and come back.
#[gpui::test]
fn regression_a_written_going_choice_stays_shown_until_the_tournaments_are_read_again(
    cx: &mut TestAppContext,
) {
    let world = World::new(seeded());
    world.data.players_are(ana_and_bo());
    let (tab, _, cx) = tab(&world, cx);
    show_players(&tab, (1, true), cx);
    let asked = world.data.asked();
    let reads = world.data.hold_reads();
    let panels = tab.read_with(cx, |tab, _| tab.panels.clone());
    panels.update(cx, |panels, cx| panels.set_going((1, 1), Going::Yes, cx));
    let shown = |cx: &mut VisualTestContext| {
        let porto = card(&tab, 1, cx);
        (porto["going"].clone(), porto["strip"]["ana_op"].clone())
    };
    let marked = (json!("ana_op"), json!(true));
    assert_eq!(shown(cx), marked, "at once");
    let deadline = Instant::now() + Duration::from_secs(20);
    while world.data.asked() == asked {
        cx.run_until_parked();
        assert_eq!(shown(cx), marked, "while it is written");
        assert!(Instant::now() < deadline, "never read again");
        std::thread::sleep(Duration::from_millis(2));
    }
    cx.run_until_parked();
    assert_eq!(world.data.going(), [(1, 1)].into(), "written");
    assert_eq!(
        card(&tab, 1, cx)["going_read"],
        Value::Null,
        "not read again yet"
    );
    assert_eq!(shown(cx), marked, "written, the new read not shown yet");
    reads.set();
    settle(&tab, cx, |told| {
        told["cards"]["1"]["going_read"] == "ana_op"
    });
    assert_eq!(shown(cx), marked, "as read again");
}

#[gpui::test]
fn test_going_filter_lists_players_and_is_off_by_default(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    world.data.players_are(ana_and_bo());
    let (tab, _, cx) = tab(&world, cx);
    let filters = told(&tab, cx)["filters"].take();
    assert_eq!(
        (&filters["going"], &filters["going_enabled"]),
        (&json!(""), &json!(true))
    );
    assert_eq!(filters["going_keys"], json!(["", GOING_ANYONE, "1", "2"]));
    assert_eq!(
        filters["going_options"],
        json!(["All tournaments", "Someone's going", "ana_op", "Bo"])
    );
}

#[gpui::test]
fn test_going_filter_is_greyed_out_without_players(cx: &mut TestAppContext) {
    let (tab, _, cx) = tab(&World::new(seeded()), cx);
    let filters = told(&tab, cx)["filters"].take();
    assert_eq!(filters["going_enabled"], false);
    assert_eq!(
        filters["going_hint"],
        "Add players in the Players tab to mark who's going"
    );
}

#[gpui::test]
fn test_going_filter_keeps_someones_or_one_players_tournaments_and_is_remembered(
    cx: &mut TestAppContext,
) {
    let world = World::new(seeded());
    world.data.players_are(ana_and_bo());
    let (tab, _, cx) = tab(&world, cx);
    show_everything(&tab, cx);
    set_going(&tab, (1, 1), Going::Yes, cx);
    set_going(&tab, (3, 2), Going::Yes, cx);
    read(&tab, cx);
    assert_eq!(
        cities(&tab, cx),
        ["Porto, Portugal", "Sydney, Australia", "Bordeaux, France"]
    );
    pick_going(&tab, GOING_ANYONE, cx);
    assert_eq!(cities(&tab, cx), ["Porto, Portugal", "Sydney, Australia"]);
    assert_eq!(world.settings.current().view.regionals.going, GOING_ANYONE);
    pick_going(&tab, "2", cx);
    assert_eq!(cities(&tab, cx), ["Sydney, Australia"]);
    let again = restarted(&world, cx);
    read(&again, cx);
    assert_eq!(told(&again, cx)["filters"]["going"], "2");
}

#[gpui::test]
fn test_going_filter_on_a_deleted_player_shows_everything(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    world
        .settings
        .update(&mut |settings| settings.view.regionals.going = "2".to_owned())
        .expect("saved");
    world.data.players_are(ana_and_bo()[..1].to_vec()); // Bo is deleted
    let (tab, _, cx) = tab(&world, cx);
    show_everything(&tab, cx);
    assert_eq!(told(&tab, cx)["filters"]["going"], "");
    assert_eq!(
        cities(&tab, cx),
        ["Porto, Portugal", "Sydney, Australia", "Bordeaux, France"]
    );
}
