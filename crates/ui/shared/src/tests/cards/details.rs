/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:31.034816
+ Revised: 	2026/12/23 15:00:29.457021
*/

//! A store event's details inside its card: opening them in two steps, closing them, and what each says.

use super::{
    made_up::{World, dragon_page, hobby_port},
    shown::Shown,
};
use crate::messages::Kind;
use bounty_board_core::testing::start;
use bounty_board_settings::{LoadProblem, SettingsRepository};
use bounty_board_stores::testing::{store_event, store_event_details};
use bounty_board_stores::{EventStatus, StoreEventDetails, open_details::MAX_OPEN, page_words};
use gpui::TestAppContext;
use serde_json::{Value, json};

/// Dragon Cards' event has a TCG+ page, Hobby Port's none; both were read for their counts.
fn stocked(cx: &mut TestAppContext) -> Shown<'_> {
    Shown::new(World::new(&[]).with_pages(), cx)
}

/// The cards with event 1's page being `page`.
pub fn with_page(page: StoreEventDetails, cx: &mut TestAppContext) -> Shown<'_> {
    let world = World::new(&[]);
    world.pages.known.set(1, Ok(page));
    Shown::new(world, cx)
}

/// The players in and the places, as the big count shows them.
pub fn count(details: &Value) -> Value {
    let summary = &details["summary"];
    json!([summary["count"], summary["places"]])
}

/// What only the second step ("More details") shows.
const MORE: [&str; 7] = [
    "2 players per team",
    "Players' identity is checked at entry or check-in",
    "986 000 000",
    "Themed Battle: Four Emperors leaders only",
    "Doors open 30 minutes early",
    "For more information, see the official website.",
    "Changes logged by TCG+",
];

#[gpui::test]
fn test_first_step_shows_players_in_big_and_the_key_facts(cx: &mut TestAppContext) {
    let mut shown = stocked(cx);
    let closed = shown.details(1);
    assert!(closed["open"] == false && closed["button"] == "Details");
    shown.click("details-1");
    let details = shown.details(1);
    assert_eq!(details["button"], "Hide details");
    assert_eq!(details["more_button"], "More details");
    assert_eq!(count(&details), json!(["12", "/ 16"]));
    let summary = &details["summary"];
    assert_eq!(
        (&summary["filled"], &summary["full"]),
        (&json!(0.75), &json!(false))
    );
    assert_eq!(summary["count_colour"], "New");
    let text = details.to_string();
    for fact in [
        "Registration open",
        "4 places left",
        "First come, first served",
        "Constructed : Standard Regulation",
    ] {
        assert!(text.contains(fact), "{fact}: {text}");
    }
    let registration = summary["facts"][1][1].as_str().expect("when");
    assert!(registration.starts_with("opens ") && registration.contains(" · closes "));
    let read = summary["read"].as_str().expect("when it was read");
    assert!(read.starts_with("Read from TCG+ on "), "{read}");
    for fact in MORE {
        assert!(!text.contains(fact), "{fact}");
    }
    assert!(shown.has("details-1-more") && !shown.has("details-1-banner"));
    let mut reads = shown.world.reads();
    reads.sort_unstable();
    let asked = "read for the cards' counts; opening Details asked nothing more";
    assert_eq!(reads, [1, 2], "{asked}");
    assert_eq!(shown.world.open_details(), (vec![1], vec![]));
}

#[gpui::test]
fn test_second_step_shows_everything_else(cx: &mut TestAppContext) {
    let mut shown = stocked(cx);
    shown.click("details-1");
    shown.click("details-1-more");
    let details = shown.details(1);
    let text = details["more"].to_string();
    for fact in MORE {
        assert!(text.contains(fact), "{fact}: {text}");
    }
    let logged = details["more"]["changes"]["lines"][0].as_str();
    let logged = logged.expect("a change");
    assert!(logged.ends_with("Places: 8 → 16"), "{logged}");
    assert!(shown.has("details-1-change-0") && !shown.has("details-1-change-1"));
    assert_eq!(details["more_button"], "Fewer details");
    let stays = "the first step stays";
    assert_eq!(count(&details), json!(["12", "/ 16"]), "{stays}");
    assert!(shown.has("details-1-banner"));
    assert_eq!(shown.world.open_details(), (vec![1], vec![1]));
    let reads = shown.world.reads().len();
    assert_eq!(reads, 2, "nothing more to read than the cards' counts");

    shown.click("details-1-more"); // "Fewer details"
    let details = shown.details(1);
    assert_eq!(details["more"], Value::Null);
    assert_eq!(count(&details), json!(["12", "/ 16"]));
    assert_eq!(shown.world.open_details(), (vec![1], vec![]));
}

#[gpui::test]
fn test_hiding_the_details_closes_both_steps(cx: &mut TestAppContext) {
    let mut shown = stocked(cx);
    shown.click("details-1");
    shown.click("details-1-more");
    shown.click("details-1"); // "Hide details"
    assert_eq!(shown.world.open_details(), (vec![], vec![]));
    shown.click("details-1");
    let details = shown.details(1);
    assert_eq!(details["open"], true);
    assert_eq!(details["more"], Value::Null, "the first step again");
}

#[gpui::test]
fn test_closing_hides_the_details_and_is_saved(cx: &mut TestAppContext) {
    let mut shown = stocked(cx);
    shown.click("details-1");
    assert!(shown.has("details-1-panel"));
    shown.click("details-1");
    assert!(!shown.has("details-1-panel"));
    assert_eq!(shown.world.open_details(), (vec![], vec![]));
}

/// The colour as drawn is in the `cards_full_*` baselines of `rendered_a_full_event_a_lottery_and_one_being_read`
/// (`cards/rendered.rs`).
#[gpui::test]
fn test_a_full_event_shows_its_count_in_the_removed_colour(cx: &mut TestAppContext) {
    let full = StoreEventDetails {
        applicants: 16,
        full: true,
        ..store_event_details(1)
    };
    let mut shown = with_page(full, cx);
    shown.click("details-1");
    let details = shown.details(1);
    let summary = &details["summary"];
    assert_eq!(count(&details), json!(["16", "/ 16"]));
    assert_eq!(
        (&summary["full"], &summary["filled"]),
        (&json!(true), &json!(1.0))
    );
    assert_eq!(summary["count_colour"], "Removed");
}

#[gpui::test]
fn test_more_players_than_places_fills_the_bar_no_further(cx: &mut TestAppContext) {
    let over = StoreEventDetails {
        applicants: 20,
        ..store_event_details(1)
    };
    let mut shown = with_page(over, cx);
    shown.click("details-1");
    assert_eq!(shown.details(1)["summary"]["filled"], 1.0);
}

#[gpui::test]
fn test_banner_enlarges_in_place_and_closes_again(cx: &mut TestAppContext) {
    let mut shown = stocked(cx);
    shown.click("details-1");
    shown.click("details-1-more");
    assert_eq!(shown.details(1)["banner"], false);
    shown.click("details-1-banner");
    assert_eq!(shown.details(1)["banner"], true);
    assert_eq!(shown.told(), [], "no dialog: the banner grows where it is");
    shown.click("details-1-banner-picture"); // "Show smaller"
    assert_eq!(shown.details(1)["banner"], false);
}

/// Opening or closing any event's details made the banner small again, and the list jumped.
#[gpui::test]
fn regression_a_banner_stays_enlarged_whatever_details_open_or_close(cx: &mut TestAppContext) {
    let world = World::new(&[]).with_pages();
    world.list(vec![hobby_port(), store_event(1)]); // above it, so it stays in sight
    let mut shown = Shown::new(world, cx);
    for part in ["details-1", "details-1-more", "details-1-banner"] {
        shown.click(part);
    }
    for open in [true, false] {
        shown.click("details-2");
        assert_eq!(shown.details(2)["open"], open);
        assert_eq!(shown.details(1)["banner"], true, "event 2's open: {open}");
    }
    for part in ["details-1-more", "details-1-more", "details-1", "details-1"] {
        shown.click(part);
    }
    shown.click("details-1-more");
    assert_eq!(shown.details(1)["banner"], true, "as it was left");
}

#[gpui::test]
fn test_lottery_hidden_capacity_and_store_only_entry(cx: &mut TestAppContext) {
    let lottery = StoreEventDetails {
        applicants: 40,
        capacity: None,
        lottery: true,
        status: EventStatus::Drawn,
        registration_opens_at: None,
        registration_closes_at: dragon_page().registration_closes_at,
        ..store_event_details(1)
    };
    let mut shown = with_page(lottery, cx);
    shown.click("details-1");
    let details = shown.details(1);
    assert_eq!(count(&details), json!(["40", null]));
    let summary = &details["summary"];
    assert_eq!(summary["filled"], Value::Null, "no bar");
    assert_eq!(
        summary["standing"],
        json!([["Lottery drawn", "Info", null]])
    );
    assert_eq!(summary["facts"][0][1], "Lottery among those who apply");
    let registration = summary["facts"][1][1].as_str().expect("when");
    assert!(registration.starts_with("closes "), "{registration}");
    let at_store = StoreEventDetails {
        at_store_only: true,
        status: EventStatus::Unknown,
        formats: Vec::new(),
        conditions: String::new(),
        notes: String::new(),
        description: String::new(),
        ..store_event_details(1)
    };
    shown.world.pages.known.set(1, Ok(at_store));
    shown.click("details-1-refresh");
    shown.click("details-1-more");
    let text = shown.details(1).to_string();
    assert!(text.contains("Entry at the store only, not through TCG+"));
    for absent in ["\"Format\"", "\"Conditions\"", "unknown"] {
        assert!(!text.contains(absent), "{absent}: {text}");
    }
}

#[gpui::test]
fn test_only_the_latest_opened_details_are_remembered(cx: &mut TestAppContext) {
    let mut shown = stocked(cx);
    let most = i64::try_from(MAX_OPEN).expect("a small number");
    let full: Vec<i64> = (1000..1000 + most).collect();
    let saved = shown
        .world
        .settings
        .update(&mut |all| all.view.stores.open_details.clone_from(&full));
    saved.expect("settings that save");
    shown.click("details-1");
    let (open, _) = shown.world.open_details();
    assert_eq!((open.len(), open.last()), (MAX_OPEN, Some(&1)));
    assert!(!open.contains(&1000));
}

#[gpui::test]
fn test_removed_events_cannot_open_details(cx: &mut TestAppContext) {
    let world = World::new(&[]).with_pages();
    world.change(|views| views[0].removed_at = Some(start()));
    let mut shown = Shown::new(world, cx);
    shown.click("details-1");
    assert_eq!(shown.details(1)["open"], false, "dimmed");
    shown.click("details-2");
    assert_eq!(shown.details(2)["open"], true);
}

/// It showed "Read at " followed by nothing.
#[gpui::test]
fn test_the_details_footer_leaves_out_the_read_time_when_there_is_none(cx: &mut TestAppContext) {
    assert_eq!(page_words().read_at(&store_event_details(1)), None);
    let mut shown = stocked(cx);
    shown.click("details-1");
    assert!(shown.has("details-1-read"), "read just now");
}

/// The settings file can't be written: nothing opens, and the user is told why.
#[gpui::test]
fn unit_details_that_cannot_be_remembered_stay_closed_and_say_why(cx: &mut TestAppContext) {
    let mut shown = stocked(cx);
    let locked = Some(LoadProblem::Locked);
    *shown.world.settings.problem.lock().expect("the problem") = locked;
    shown.click("details-1");
    assert_eq!(shown.details(1)["open"], false);
    let (kind, why) = shown.told().pop().expect("a message");
    assert!(
        kind == Kind::Failure && why.starts_with("Could not save the setting:"),
        "{why}"
    );
    assert_eq!(shown.world.reads().len(), 2, "and nothing more is read");
}
