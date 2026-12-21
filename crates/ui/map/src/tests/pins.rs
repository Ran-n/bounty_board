/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:21.138783
+ Revised: 	2026/12/21 02:55:59.164290
*/

//! The pins: one line of city and day with the rest in the tooltip, venues sharing a pin, labels that turn or are left
//! off where there is no room (`tests/ui/test_views_state_and_map.py`, `test_map_dots.py`, `test_map_fixes.py`).

use super::{
    demo::{FAR, PORTO, bordeaux_at, crowd, held, located, seeded, tournament},
    made_up::World,
    support::{
        SPAIN, by_tip, opened, panel, pin_texts, pins, read, resize, tab, tap, tip, told, zoom_map,
    },
};
use crate::draw::fill_of;
use bounty_board_core::{
    geo::Coordinates,
    money::{Money, TicketPrice},
    testing::start,
};
use bounty_board_map::{Fill, Glyph, Ident, PinRole, Side, Size};
use bounty_board_ui_shared::{tab::MapTarget, theme};
use gpui::TestAppContext;
use serde_json::json;

/// A camera centre that shows Porto and Bordeaux with their labels at zoom 6.
const IBERIA: (f64, f64) = (43.0, -4.6);
/// A camera centre just east of Porto.
const EAST_OF_PORTO: (f64, f64) = (41.15, -8.3);

fn priced() -> World {
    let mut views = located(seeded());
    views[0].price = Some(TicketPrice {
        money: Some(Money::new(3800, "EUR")),
        checked_at: start(),
    });
    World::new(views, Vec::new())
}

#[gpui::test]
fn test_map_pins_are_one_line_of_city_and_day_with_the_rest_in_the_tooltip(
    cx: &mut TestAppContext,
) {
    let (tab, cx) = tab(&priced(), cx);
    zoom_map(&tab, 6.0, IBERIA, cx);
    assert_eq!(
        pin_texts(&tab, cx),
        ["", "Bordeaux · 07 NOV", "Porto · 10 OCT"],
        "Sydney is off the map: no label"
    );
    let mut tips: Vec<String> = pins(&tab, cx).iter().map(tip).collect();
    tips.sort();
    let expected = [
        "Bordeaux · Regional · 07 NOV",
        "Porto · Regional · 10 OCT · €38",
        "Sydney · Regional · 20 OCT",
    ];
    assert_eq!(tips, expected);
    assert_eq!(
        told(&tab, cx)["status"],
        "3 upcoming tournaments on the map"
    );
}

#[gpui::test]
fn test_map_pins_are_cup_dots_without_flags(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(located(seeded()), Vec::new()), cx);
    zoom_map(&tab, 6.0, SPAIN, cx);
    let pins = pins(&tab, cx);
    assert_eq!(pins.len(), 3);
    assert!(
        pins.iter().all(|pin| pin.glyph() == Glyph::Cup),
        "a cup on each dot, and no flag: a pin draws none"
    );
}

#[gpui::test]
fn test_a_label_with_a_dot_on_each_side_is_left_off_until_zoomed_in(cx: &mut TestAppContext) {
    let mut views = located(seeded());
    views[1].coordinates = Some(Coordinates::new(41.15, -9.22)); // Porto between two venues a dot's width away
    views[2].coordinates = Some(Coordinates::new(41.15, -8.0));
    let (tab, cx) = tab(&World::new(views, Vec::new()), cx);
    zoom_map(&tab, 6.0, EAST_OF_PORTO, cx);
    assert_eq!(
        pins(&tab, cx).len(),
        3,
        "crowded venues each keep their dot; no cluster pin hides them"
    );
    assert_eq!(
        pin_texts(&tab, cx),
        ["", "Bordeaux · 07 NOV", "Sydney · 20 OCT"]
    );
    assert_eq!(
        by_tip(&tab, "Bordeaux", cx).side,
        Side::Left,
        "its right is Porto's dot: it went left"
    );
    tap(&tab, "Porto", cx); // an unlabelled dot still opens its venue
    assert_eq!(
        panel(&tab, cx)["tournaments"][0]["venue"],
        "Porto, Portugal"
    );
    zoom_map(&tab, 9.0, EAST_OF_PORTO, cx);
    assert_eq!(
        pin_texts(&tab, cx),
        ["Bordeaux · 07 NOV", "Porto · 10 OCT", "Sydney · 20 OCT"]
    );
    let before = pins(&tab, cx);
    zoom_map(&tab, 9.5, EAST_OF_PORTO, cx); // no label comes or goes
    assert_eq!(
        pins(&tab, cx)
            .iter()
            .map(|pin| pin.side)
            .collect::<Vec<_>>(),
        before.iter().map(|pin| pin.side).collect::<Vec<_>>()
    );
}

#[gpui::test]
fn test_a_label_goes_left_where_its_right_is_taken(cx: &mut TestAppContext) {
    let views = bordeaux_at(Coordinates::new(41.15, -8.0)); // just east of Porto, under Porto's label at zoom 6
    let (tab, cx) = tab(&World::new(views, Vec::new()), cx);
    zoom_map(&tab, 6.0, EAST_OF_PORTO, cx);
    assert_eq!(
        pin_texts(&tab, cx),
        ["", "Bordeaux · 07 NOV", "Porto · 10 OCT"]
    );
    assert_eq!(by_tip(&tab, "Porto", cx).side, Side::Left);
    assert_eq!(by_tip(&tab, "Bordeaux", cx).side, Side::Right);
}

#[gpui::test]
fn test_a_label_by_the_right_edge_of_the_map_turns_inwards_and_follows_the_camera(
    cx: &mut TestAppContext,
) {
    let (tab, cx) = tab(&World::new(located(seeded()), Vec::new()), cx);
    resize(&tab, Size::new(1000.0, 560.0), cx);
    zoom_map(&tab, 6.0, (41.15, -8.61), cx); // Porto mid-map
    assert_eq!(by_tip(&tab, "Porto", cx).side, Side::Right);
    zoom_map(&tab, 6.0, (41.15, -18.5), cx); // panned: Porto ~50 px from the right edge, no room for its label there
    assert_eq!(by_tip(&tab, "Porto", cx).side, Side::Left);
    zoom_map(&tab, 6.0, (41.16, -18.5), cx); // a small pan that changes nothing
    assert_eq!(by_tip(&tab, "Porto", cx).side, Side::Left);
}

#[gpui::test]
fn test_labels_wait_for_the_window_to_report_the_camera(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(located(seeded()), Vec::new()), cx);
    assert_eq!(
        told(&tab, cx)["moved"],
        false,
        "a first start frames every pin; nothing is remembered yet"
    );
    assert!(pin_texts(&tab, cx).contains(&"Porto · 10 OCT".to_owned()));
}

#[gpui::test]
fn test_map_zoomed_out_shows_a_pin_on_each_city(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(located(seeded()), Vec::new()), cx);
    zoom_map(&tab, 2.0, SPAIN, cx);
    let pins = pins(&tab, cx);
    let mut places: Vec<(i64, i64)> = pins
        .iter()
        .map(|pin| {
            (
                (pin.at.latitude * 1e6).round() as i64,
                (pin.at.longitude * 1e6).round() as i64,
            )
        })
        .collect();
    places.sort_unstable();
    assert_eq!(
        places,
        [
            (-33_870_000, 151_210_000),
            (41_150_000, -8_610_000),
            (44_840_000, -580_000)
        ]
    );
    let tips: Vec<String> = pins.iter().map(tip).collect();
    let later_first = [
        "Bordeaux · Regional · 07 NOV",
        "Sydney · Regional · 20 OCT",
        "Porto · Regional · 10 OCT",
    ];
    assert_eq!(
        tips, later_first,
        "later events first: the soonest is drawn on top"
    );
}

#[gpui::test]
fn test_map_venues_on_one_spot_share_a_pin_that_zooms_in(cx: &mut TestAppContext) {
    let world = World::new(bordeaux_at(Coordinates::new(41.17, -8.63)), Vec::new()); // Bordeaux's venue moved across Porto
    let (tab, cx) = tab(&world, cx);
    zoom_map(&tab, 2.0, SPAIN, cx);
    let shared = by_tip(&tab, "Porto", cx);
    assert_eq!(
        shared.label.as_deref(),
        Some("Porto · 10 OCT +1"),
        "the soonest venue's label, counting the other event"
    );
    assert!((shared.at.latitude - 41.16).abs() < 1e-3 && (shared.at.longitude + 8.62).abs() < 1e-3);
    assert_eq!(
        tip(&shared),
        "Porto · Regional · 10 OCT\nBordeaux · Regional · 07 NOV"
    );
    tap(&tab, "Porto", cx);
    let camera = told(&tab, cx)["camera"].clone();
    assert!(camera[2].as_f64().expect("a zoom") >= 3.0);
    assert_eq!(panel(&tab, cx), json!(null));
}

#[gpui::test]
fn test_map_tapping_a_pin_opens_its_panel_and_draws_it_selected_on_top(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(located(seeded()), Vec::new()), cx);
    zoom_map(&tab, 2.0, SPAIN, cx);
    tap(&tab, "Porto", cx);
    assert_eq!(
        panel(&tab, cx)["tournaments"][0]["venue"],
        "Porto, Portugal"
    );
    let pins = pins(&tab, cx);
    let last = pins.last().expect("pins");
    assert!(tip(last).starts_with("Porto") && last.label.as_deref() == Some("Porto · 10 OCT"));
    assert_eq!(
        last.fill(),
        Fill::Selected,
        "the selected pin is drawn on top, in the selected colour"
    );
    let palette = cx.update(|_, cx| *theme::active(cx));
    assert_eq!(fill_of(last.fill(), &palette), palette.fg);
}

#[gpui::test]
fn test_map_zooming_relays_the_pins_without_rebuilding_the_map(cx: &mut TestAppContext) {
    let (tab, cx) = tab(
        &World::new(bordeaux_at(Coordinates::new(41.15, -8.0)), Vec::new()),
        cx,
    );
    zoom_map(&tab, 6.0, EAST_OF_PORTO, cx);
    assert_eq!(by_tip(&tab, "Porto", cx).side, Side::Left);
    zoom_map(&tab, 9.0, EAST_OF_PORTO, cx); // room on the right now
    assert_eq!(by_tip(&tab, "Porto", cx).side, Side::Right);
    let camera = told(&tab, cx)["camera"].clone();
    assert_eq!(
        camera,
        json!([EAST_OF_PORTO.0, EAST_OF_PORTO.1, 9.0]),
        "the camera stays where it was moved"
    );
}

#[gpui::test]
fn test_map_shares_one_pin_per_venue(cx: &mut TestAppContext) {
    let utrecht = Coordinates::new(52.09, 5.12);
    let mut alpha = tournament(
        10,
        held("Alpha", "December 5-6, 2026", "Utrecht, Netherlands"),
    );
    let mut beta = tournament(
        11,
        held("Beta", "December 12, 2026", "Utrecht, Netherlands"),
    );
    (alpha.coordinates, beta.coordinates) = (Some(utrecht), Some(utrecht));
    let (tab, cx) = tab(&World::new(vec![alpha, beta], Vec::new()), cx);
    zoom_map(&tab, 6.0, (52.09, 5.12), cx);
    assert_eq!(pin_texts(&tab, cx), ["Utrecht · 05 DEC +1"]);
    assert_eq!(
        tip(&pins(&tab, cx)[0]),
        "Utrecht · Regional · 05 DEC · 2 events"
    );
    tap(&tab, "Utrecht", cx);
    let shown = panel(&tab, cx);
    assert_eq!(shown["tournaments"][0]["organizer"], "Alpha");
    assert_eq!(shown["tournaments"][1]["organizer"], "Beta");
}

#[gpui::test]
fn test_a_shared_pin_for_many_venues_lists_the_first_and_counts_the_rest(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(crowd(9), Vec::new()), cx);
    zoom_map(&tab, 2.0, SPAIN, cx);
    let pins = pins(&tab, cx);
    assert_eq!(pins.len(), 1);
    let lines = pins[0].tooltip();
    assert_eq!(
        (lines.len(), lines.last().map(String::as_str)),
        (9, Some("+1 more"))
    );
}

#[gpui::test]
fn test_a_shared_pin_labels_the_soonest_venue_and_counts_every_other_event(
    cx: &mut TestAppContext,
) {
    let (tab, cx) = tab(&World::new(crowd(4), Vec::new()), cx);
    zoom_map(&tab, 6.0, SPAIN, cx);
    assert_eq!(pin_texts(&tab, cx), ["Venue · 01 DEC +3"]);
}

#[gpui::test]
fn test_shared_pin_names_every_type_there(cx: &mut TestAppContext) {
    let main = tournament(20, held("Main", "November 7-8, 2026", "Porto, Portugal"));
    let mut side = tournament(21, held("Side", "November 7, 2026", "Porto, Portugal"));
    side.tournament = "Extra Grand Battle".to_owned();
    let (tab, cx) = tab(&World::new(located(vec![main, side]), Vec::new()), cx);
    zoom_map(&tab, 6.0, SPAIN, cx); // one pin: its tooltip names both types, its label counts the second event
    assert_eq!(
        tip(&pins(&tab, cx)[0]),
        "Porto · Regional and EGB · 07 NOV · 2 events"
    );
    assert_eq!(pin_texts(&tab, cx), ["Porto · 07 NOV +1"]);
}

#[gpui::test]
fn test_the_tooltip_lists_the_venues(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(located(seeded()), Vec::new()), cx);
    assert_eq!(tip(&by_tip(&tab, "Porto", cx)), "Porto · Regional · 10 OCT");
}

#[gpui::test]
fn test_a_tap_calls_on_tap(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(located(seeded()), Vec::new()), cx);
    tap(&tab, "Sydney", cx);
    assert_eq!(tab.read_with(cx, |tab, _| tab.choices.selected), Some(FAR));
}

#[gpui::test]
fn test_the_fill_and_outline_follow_the_palette(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(located(seeded()), Vec::new()), cx);
    let palette = cx.update(|_, cx| *theme::active(cx));
    tap(&tab, "Porto", cx);
    let selected = by_tip(&tab, "Porto", cx);
    assert_eq!(fill_of(selected.fill(), &palette), palette.fg);
    let soon = by_tip(&tab, "Bordeaux", cx);
    assert_eq!(
        fill_of(soon.fill(), &palette),
        palette.primary,
        "the accent: seven weeks away"
    );
    assert_eq!(told(&tab, cx)["pins"].as_array().map(Vec::len), Some(3));
}

#[gpui::test]
fn test_a_past_tournament_is_a_removed_coloured_pin_with_no_countdown_badge(
    cx: &mut TestAppContext,
) {
    let mut past = tournament(30, held("Past", "August 15-16, 2026", "Porto, Portugal"));
    past.coordinates = Some(PORTO);
    let (tab, cx) = opened(&World::new(vec![past], Vec::new()), cx);
    let over = MapTarget::Tournament {
        id: 30,
        located: true,
        address: String::new(),
    };
    tab.update(cx, |tab, cx| tab.focus(&over, cx)); // a past one is only shown in focus
    read(&tab, cx);
    assert_eq!(
        panel(&tab, cx)["tournaments"][0]["badges"],
        json!([]),
        "no badges at all"
    );
    tab.update(cx, |tab, cx| tab.select(None, cx));
    let pin = by_tip(&tab, "Porto", cx);
    assert_eq!(
        (pin.lead().ident, pin.fill()),
        (Ident::Event(30), Fill::Role(PinRole::Removed))
    );
}
