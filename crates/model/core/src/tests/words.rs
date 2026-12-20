/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:55:02.769810
+ Revised: 	2026/12/20 03:03:02.041427
*/

//! The window's words: the ported cases of `tests/ui/test_formatting.py`, of `test_remembered_open_state.py`,
//! `test_ui_fixes.py` and `tests/i18n/test_translated.py` that word something, and what they left untested.

use crate::log_capture::logs_at;
use crate::money::{Money, TicketPrice};
use crate::words::{
    Words, maps_link, parse_bounded_int, parse_keywords, price_label, remembered, shorten, words,
};
use bounty_board_i18n::Translator;
use jiff::{Timestamp, ToSpan, tz::TimeZone};
use std::collections::BTreeSet;
use tracing::Level;

fn now() -> Timestamp {
    "2026-10-04T12:00:00Z".parse().expect("a moment")
}

/// Runs `check` on the words of `language`, on a clock at UTC.
fn speaking<T>(language: &str, check: impl FnOnce(Words<'_>) -> T) -> T {
    let translator = Translator::bundled();
    translator.choose(language);
    check(Words::new(&translator, TimeZone::UTC))
}

#[test]
fn test_countdown() {
    let cases = [
        (None, None),
        (Some(-1), None),
        (Some(0), Some("TODAY")),
        (Some(1), Some("TOMORROW")),
        (Some(9), Some("in 9d")),
    ];
    for (days, text) in cases {
        let shown = speaking("en", |words| words.countdown(days));
        assert_eq!(shown.as_deref(), text, "{days:?}");
    }
}

#[test]
fn test_relative_time() {
    let cases = [
        (5.seconds(), "just now"),
        (5.minutes(), "5 min ago"),
        (3.hours(), "3 h ago"),
        (48.hours(), "2 d ago"),
        (-5.hours(), "just now"),
    ];
    for (age, text) in cases {
        let then = now() - age;
        let shown = speaking("en", |words| words.relative_time(then, now()));
        assert_eq!(shown, text);
    }
}

#[test]
fn test_relative_time_old_shows_date() {
    let shown = speaking("en", |words| {
        words.relative_time(now() - (90 * 24).hours(), now())
    });
    assert!(shown.ends_with("2026"), "{shown}");
}

#[test]
#[expect(
    clippy::approx_constant,
    reason = "a distance in km, the value of the Python test, not pi"
)]
fn test_distance_label() {
    speaking("en", |words| {
        assert_eq!(words.distance(None), None);
        assert_eq!(words.distance(Some(3.14)).as_deref(), Some("3.1 km"));
        assert_eq!(words.distance(Some(312.6)).as_deref(), Some("313 km"));
    });
}

#[test]
fn test_parse_keywords_trims_and_dedupes() {
    assert_eq!(
        parse_keywords(" fest, Treasure ,, FEST,regional"),
        ["fest", "Treasure", "regional"]
    );
    assert!(parse_keywords("").is_empty());
}

#[test]
fn test_parse_bounded_int() {
    let cases = [
        ("14", Some(14)),
        (" 0 ", Some(0)),
        ("91", None),
        ("-1", None),
        ("x", None),
    ];
    for (text, value) in cases {
        assert_eq!(parse_bounded_int(text, 0, 90), value, "{text:?}");
    }
}

#[test]
fn test_price_note_says_where_a_price_came_from() {
    let checked_at = "2026-10-05T12:00:00Z".parse().expect("a moment");
    let read = |money| TicketPrice { money, checked_at };
    speaking("en", |words| {
        assert_eq!(words.price_note(None), "Ticket page not read yet");
        let none = words.price_note(Some(&read(None)));
        assert!(
            none.starts_with("No price shown on the ticket page (checked "),
            "{none}"
        );
        let found = words.price_note(Some(&read(Some(Money::new(3800, "EUR")))));
        assert!(
            found.starts_with("From the ticket page, checked "),
            "{found}"
        );
    });
}

#[test]
fn unit_a_price_badge_shows_only_a_price_that_is_known() {
    let checked_at = now();
    let price = |money| TicketPrice { money, checked_at };
    assert_eq!(price_label(None), None);
    assert_eq!(price_label(Some(&price(None))), None);
    let known = price(Some(Money::new(3850, "EUR")));
    assert_eq!(price_label(Some(&known)).as_deref(), Some("€38.50"));
}

#[test]
fn test_formatting_in_the_language_in_use() {
    speaking("es", |words| {
        assert_eq!(words.countdown(Some(0)).as_deref(), Some("HOY"));
        assert_eq!(words.countdown(Some(3)).as_deref(), Some("en 3 d"));
        assert_eq!(
            words.relative_time(now() - 5.minutes(), now()),
            "hace 5 min"
        );
        assert_eq!(words.distance(Some(2.5)).as_deref(), Some("2,5 km"));
    });
}

#[test]
fn test_store_event_kinds_keep_official_names_and_translate_other() {
    speaking("es", |words| {
        assert_eq!(words.store_kind("Store Championship"), "Store Championship");
        assert_eq!(words.store_kind("Other"), "Otro");
    });
}

#[test]
fn test_lists_are_joined_the_way_each_language_writes_them() {
    for (language, expected) in [("en", "Standard, Extra"), ("ja", "Standard、Extra")] {
        let shown = speaking(language, |words| words.listed(["Standard", "Extra"]));
        assert_eq!(shown, expected);
    }
}

#[test]
fn unit_a_list_in_a_sentence_ends_in_and() {
    speaking("en", |words| {
        assert_eq!(words.listed_and::<&str>(&[]), "");
        assert_eq!(words.listed_and(&["A"]), "A");
        assert_eq!(words.listed_and(&["A", "B", "C"]), "A, B and C");
    });
}

#[test]
fn regression_long_messages_are_cut_at_a_word_with_an_ellipsis() {
    let cases = [
        ("short", 10, "short"),
        (
            "The site answered with a very long refusal",
            20,
            "The site answered…",
        ),
        ("The site answered with", 10, "The site…"),
        ("Averyveryverylongword", 8, "Averyve…"),
        ("exactly ten", 11, "exactly ten"),
        ("one two, three", 9, "one two…"),
        ("ñandú日本 largo", 8, "ñandú日本…"),
        ("anything", 0, ""),
    ];
    for (text, limit, cut) in cases {
        assert_eq!(shorten(text, limit), cut);
        assert!(shorten(text, limit).chars().count() <= limit);
    }
}

#[test]
fn test_remembered_ids_are_sorted_and_only_the_existing_ones() {
    let existing: BTreeSet<i64> = [1, 2, 3].into();
    assert_eq!(remembered([3, 1, 9], Some(&existing)), [1, 3]);
    assert_eq!(remembered([3, 1], None), [1, 3]);
    assert!(remembered([], Some(&existing)).is_empty());
}

#[test]
fn unit_a_maps_link_escapes_the_place_as_python_quotes_it() {
    let link = maps_link("Rúa do Príncipe 1/2, Vigo & more~");
    let query = "R%C3%BAa%20do%20Pr%C3%ADncipe%201/2%2C%20Vigo%20%26%20more~";
    assert_eq!(
        link,
        format!("https://www.google.com/maps/search/?api=1&query={query}")
    );
}

#[test]
fn unit_the_shared_words_speak_the_language_in_use_on_this_pcs_clock() {
    let shown = words().local_stamp(now());
    assert!(shown.contains("2026"), "{shown}");
}

/// A day has no time to show in a style that asks for one: that is logged, and the day still reads.
#[test]
fn test_a_day_in_a_style_with_a_time_is_logged_and_still_shown() {
    let day = jiff::civil::date(2026, 10, 4);
    let (shown, log) = logs_at(Level::ERROR, || {
        speaking("en", |words| words.written(day.into(), "stamp"))
    });
    assert_eq!(shown, "2026-10-04");
    assert!(log.contains("a date can't be shown in stamp"), "{log}");
}
