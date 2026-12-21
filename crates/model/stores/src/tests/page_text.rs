/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:15.504575
+ Revised: 	2026/12/20 22:11:12.685157
*/

//! What a store event's card and its details say, in each state of the event's page.

use crate::page_text::{moment_text, written_or_stored};
use crate::testing::{five_euros, madrid, store_event, store_event_details, utc};
use crate::{
    Badge, EventStatus, LoggedChange, PageWords, ReadProblem, StoreEvent, StoreEventDetails,
    Summary, Tone, page_words,
};
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::money::Money;
use bounty_board_i18n::{NeedsTimeOfDay, Translator};
use jiff::Timestamp;
use jiff::civil::date;

fn english() -> Translator {
    let tr = Translator::bundled();
    tr.choose("en");
    tr
}

fn summary(page: &StoreEventDetails) -> Summary {
    let tr = english();
    PageWords::new(&tr, madrid()).summary(page)
}

fn texts(badges: &[Badge]) -> Vec<(&str, Tone)> {
    badges
        .iter()
        .map(|badge| (badge.text.as_str(), badge.tone))
        .collect()
}

fn at(day: i8, hour: i8) -> Timestamp {
    utc(date(2026, 10, day).at(hour, 0, 0, 0))
}

/// 12 of 16 in, closing on the 9th.
fn page() -> StoreEventDetails {
    StoreEventDetails {
        applicants: 12,
        registration_closes_at: Some(at(9, 20)),
        read_at: Some(at(4, 10)),
        ..store_event_details(1)
    }
}

#[test]
fn unit_the_first_step_says_who_is_in_where_it_stands_and_the_key_facts() {
    let shown = summary(&page());
    let entrants = &shown.entrants;
    assert_eq!(
        (entrants.count.as_str(), entrants.places.as_deref()),
        ("12", Some("/ 16"))
    );
    assert_eq!(entrants.filled, Some(0.75));
    assert!(!entrants.full);
    assert_eq!(
        texts(&shown.badges),
        [
            ("Registration open", Tone::New),
            ("4 places left", Tone::Info)
        ]
    );
    let facts: Vec<(&str, &str)> = shown
        .facts
        .iter()
        .map(|fact| (fact.name.as_str(), fact.value.as_str()))
        .collect();
    assert_eq!(facts[0], ("Entry", "First come, first served"));
    assert_eq!(facts[1].0, "Registration");
    assert!(
        facts[1].1.starts_with("opens ") && facts[1].1.contains(" · closes "),
        "{facts:?}"
    );
    assert_eq!(facts[2], ("Format", "Constructed : Standard Regulation"));
}

#[test]
fn unit_each_status_has_its_badge_and_an_unknown_one_none() {
    for (status, badge) in [
        (EventStatus::Accepting, ("Registration open", Tone::New)),
        (EventStatus::Closed, ("Registration closed", Tone::Plain)),
        (EventStatus::Drawn, ("Lottery drawn", Tone::Info)),
        (EventStatus::Running, ("Under way", Tone::Soon)),
        (EventStatus::Finished, ("Finished", Tone::Plain)),
    ] {
        let page = StoreEventDetails {
            status,
            capacity: None,
            ..page()
        };
        assert_eq!(texts(&summary(&page).badges), [badge]);
    }
    let unknown = StoreEventDetails {
        status: EventStatus::Unknown,
        capacity: None,
        ..page()
    };
    assert_eq!(summary(&unknown).badges, []);
}

#[test]
fn unit_a_full_event_says_so_and_more_players_than_places_fill_no_more_than_all() {
    for (applicants, full, badges) in [
        (16, true, vec!["Registration open", "FULL"]),
        (20, false, vec!["Registration open"]),
    ] {
        let shown = summary(&StoreEventDetails {
            applicants,
            full,
            ..page()
        });
        assert_eq!(shown.entrants.filled, Some(1.0));
        assert_eq!(shown.entrants.full, full);
        let texts: Vec<&str> = shown
            .badges
            .iter()
            .map(|badge| badge.text.as_str())
            .collect();
        assert_eq!(texts, badges);
    }
    let no_places = StoreEventDetails {
        capacity: Some(0),
        ..page()
    };
    assert_eq!(summary(&no_places).entrants.filled, Some(1.0));
}

#[test]
fn unit_how_places_are_given_and_what_is_left_out() {
    let lottery = summary(&StoreEventDetails {
        lottery: true,
        capacity: None,
        registration_opens_at: None,
        ..page()
    });
    assert_eq!(lottery.facts[0].value, "Lottery among those who apply");
    assert!(lottery.facts[1].value.starts_with("closes "));
    assert_eq!(lottery.entrants.places, None);
    assert_eq!(lottery.entrants.filled, None);
    let at_store = summary(&StoreEventDetails {
        at_store_only: true,
        lottery: true,
        formats: Vec::new(),
        registration_opens_at: None,
        registration_closes_at: None,
        ..page()
    });
    let facts: Vec<&str> = at_store
        .facts
        .iter()
        .map(|fact| fact.value.as_str())
        .collect();
    assert_eq!(facts, ["Entry at the store only, not through TCG+"]);
}

fn pairs(facts: &[crate::Fact]) -> Vec<(&str, &str)> {
    facts
        .iter()
        .map(|fact| (fact.name.as_str(), fact.value.as_str()))
        .collect()
}

#[test]
fn unit_the_second_step_holds_everything_else_that_has_a_value() {
    let tr = english();
    let words = PageWords::new(&tr, madrid());
    let more = words.more(&StoreEventDetails {
        team_size: 2,
        identity_check: true,
        ..page()
    });
    assert_eq!(
        pairs(&more.facts),
        [
            ("Teams", "2 players per team"),
            (
                "Identity check",
                "Players' identity is checked at entry or check-in"
            ),
            ("Store phone", "986 000 000"),
        ]
    );
    assert_eq!(
        pairs(&more.texts),
        [
            ("Conditions", "Themed Battle: Four Emperors leaders only"),
            ("Store notes", "Doors open 30 minutes early"),
            (
                "About the event",
                "For more information, see the official website."
            ),
        ]
    );
}

#[test]
fn unit_the_second_step_lists_what_changed() {
    let tr = english();
    let change = LoggedChange {
        at: at(1, 9),
        field: "capacity".to_owned(),
        old: "8".to_owned(),
        new: "16".to_owned(),
    };
    let more = PageWords::new(&tr, madrid()).more(&StoreEventDetails {
        changes: vec![change],
        ..page()
    });
    let [(when, logged)] = more.changes.as_slice() else {
        panic!("one change: {:?}", more.changes);
    };
    assert_eq!(*when, at(1, 9));
    assert_eq!(
        (logged.old.as_str(), logged.new.as_str()),
        ("8", "16"),
        "{logged:?}"
    );
}

#[test]
fn unit_a_page_with_nothing_else_has_an_empty_second_step() {
    let tr = english();
    let bare = PageWords::new(&tr, madrid()).more(&StoreEventDetails {
        phone: String::new(),
        conditions: String::new(),
        notes: String::new(),
        description: String::new(),
        ..page()
    });
    assert!(bare.facts.is_empty() && bare.texts.is_empty() && bare.changes.is_empty());
}

/// It showed "Read from TCG+ at " followed by nothing.
#[test]
fn unit_when_the_page_was_read_is_left_out_when_nobody_knows() {
    let tr = english();
    let words = PageWords::new(&tr, madrid());
    assert_eq!(words.read_at(&store_event_details(1)), None);
    let read = words.read_at(&page()).expect("read");
    let when = moment_text(&tr, &madrid(), at(4, 10), "day_month_time");
    assert_eq!(read, format!("Read from TCG+ at {when}"));
    assert!(read.contains("12:00"), "on the given clock: {read}");
}

fn card(
    event: &StoreEvent,
    page: Option<&StoreEventDetails>,
    problem: Option<&ReadProblem>,
) -> Vec<(String, Tone, String)> {
    let tr = english();
    let badges = PageWords::new(&tr, madrid()).card_badges(event, page, problem);
    badges
        .into_iter()
        .map(|badge| (badge.text, badge.tone, badge.hint.unwrap_or_default()))
        .collect()
}

fn badge(text: &str, tone: Tone, hint: &str) -> (String, Tone, String) {
    (text.to_owned(), tone, hint.to_owned())
}

#[test]
fn unit_a_card_shows_the_fee_the_places_and_the_lottery() {
    let fee = badge(
        &format!("{} entry", five_euros().label()),
        Tone::Plain,
        "Entry fee",
    );
    let places = badge("16 places", Tone::Plain, "Maximum players");
    assert_eq!(card(&store_event(1), None, None), [fee, places.clone()]);
    let free = StoreEvent {
        entry_fee: Some(Money::new(0, "EUR")),
        lottery: true,
        ..store_event(1)
    };
    assert_eq!(
        card(&free, None, None),
        [
            badge("Free", Tone::Plain, "Entry fee"),
            places,
            badge(
                "LOTTERY",
                Tone::Info,
                "Places are drawn by lottery among those who apply"
            ),
        ]
    );
    let bare = StoreEvent {
        entry_fee: None,
        capacity: None,
        ..store_event(1)
    };
    assert_eq!(card(&bare, None, None), []);
}

#[test]
fn unit_a_read_page_says_how_many_are_in_instead_of_the_places() {
    let event = StoreEvent {
        entry_fee: None,
        ..store_event(1)
    };
    let shown = card(&event, Some(&page()), None);
    let [(text, tone, hint)] = shown.as_slice() else {
        panic!("{shown:?}");
    };
    assert_eq!((text.as_str(), *tone), ("12 / 16 players", Tone::Plain));
    assert!(
        hint.starts_with("Players entered on TCG+ · read "),
        "{hint}"
    );
    let full = StoreEventDetails {
        full: true,
        read_at: None,
        ..page()
    };
    assert_eq!(
        card(&event, Some(&full), None),
        [badge("12 / 16 players", Tone::Removed, "")]
    );
    for (applicants, text) in [(1, "1 player"), (7, "7 players")] {
        let hidden = StoreEventDetails {
            applicants,
            capacity: None,
            read_at: None,
            ..page()
        };
        assert_eq!(
            card(&event, Some(&hidden), None),
            [badge(text, Tone::Plain, "")]
        );
    }
}

#[test]
fn unit_a_page_that_cannot_be_read_says_why_in_words() {
    let event = StoreEvent {
        entry_fee: None,
        ..store_event(1)
    };
    let gone = ReadProblem::Source(SourceError::Missing("HTTP 404".to_owned()));
    let why = "TCG+ no longer has this page: it may have been removed.";
    assert_eq!(
        card(&event, None, Some(&gone)),
        [badge(
            "16 places",
            Tone::Plain,
            &format!("Couldn't read the players in: {why}")
        )]
    );
    let tr = english();
    let words = PageWords::new(&tr, madrid());
    assert_eq!(
        words.failed(&gone),
        format!("Couldn't read the event from TCG+: {why}")
    );
    assert_eq!(
        words.failed(&ReadProblem::Bug),
        "Couldn't read the event from TCG+: Something went wrong inside the app. The details are in the log."
    );
}

#[test]
fn unit_the_words_in_use_are_the_window_s_own() {
    assert!(page_words().read_at(&page()).is_some());
}

/// A moment the language can't write is shown as it is stored, and the reason is logged.
#[test]
fn unit_a_moment_that_cant_be_written_is_shown_as_stored_and_logged() {
    let at = at(4, 10);
    let cant = Err(NeedsTimeOfDay {
        style: "day_month_time".to_owned(),
    });
    let (shown, log) = logs_at(tracing::Level::ERROR, || written_or_stored(cant, at));
    assert_eq!(shown, at.to_string());
    assert!(log.contains("bounty_board::stores"), "{log}");
    assert!(
        log.contains(&format!("the moment {at} can't be shown")),
        "{log}"
    );
    assert!(log.contains("needs a time of day"), "{log}");
    let written = written_or_stored(Ok("Sun 4 Oct".to_owned()), at);
    assert_eq!(written, "Sun 4 Oct");
}
