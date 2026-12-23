/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:22.021889
+ Revised: 	2026/12/15 21:06:10.750722
*/

//! `tests/domain/test_players.py`: which values each field takes.

use crate::validation::field_error;
use jiff::civil::{Date, date};
use proptest::prelude::*;
use proptest::strategy::ValueTree;

const TODAY: Date = date(2026, 10, 5);

#[test]
fn test_field_error() {
    let cases = [
        ("email", "ana@example.com", true),
        ("email", "ana@example", false),
        ("email", "not an email", false),
        ("phone", "+34 600 123 456", true),
        ("phone", "(555) 123-4567", true),
        ("phone", "call me", false),
        ("phone_country", "ES", true),
        ("phone_country", "es", true),
        ("phone_country", "+34", false),
        ("phone_country", "Spain", false),
        ("phone_country", "ZZ", false),
        ("country", "Spain", true),
        ("country", "réunion", true),
        ("country", "ES", false),
        ("country", "Narnia", false),
        ("username", "Ana_Lago 99!", true),
        ("bandai_id", "0123456789", true),
        ("bandai_id", "ABC123", false),
        ("birth_date", "2001-04-23", true),
        ("birth_date", "23/04/2001", false),
        ("birth_date", "2027-01-01", false),
        ("first_name", "anything goes", true),
        ("alert_email", "ana@example.com", true),
        ("alert_email", "ana@example", false),
        ("telegram_chat_id", "424242", true),
        ("telegram_chat_id", "-100123", true),
        ("telegram_chat_id", "@ana", false),
        ("email", "   ", true), // empty is always fine
    ];
    for (name, value, ok) in cases {
        assert_eq!(
            field_error(name, value, TODAY).is_none(),
            ok,
            "{name} = {value:?}"
        );
    }
}

#[test]
fn unit_each_field_says_what_is_wrong_in_words() {
    let cases = [
        ("email", "x", "Enter an email like name@example.com"),
        ("alert_email", "x", "Enter an email like name@example.com"),
        (
            "telegram_chat_id",
            "x",
            "A chat ID is digits only (a group's starts with -)",
        ),
        (
            "phone_country",
            "x",
            "Pick the phone's country from the list",
        ),
        ("country", "x", "Pick the country from the list"),
        ("phone", "x", "Use digits, spaces and an optional leading +"),
        ("bandai_id", "x", "The player ID is digits only"),
        ("birth_date", "x", "Use YYYY-MM-DD, e.g. 2001-04-23"),
        ("birth_date", "2027-01-01", "The date is in the future"),
    ];
    for (name, value, words) in cases {
        assert_eq!(
            field_error(name, value, TODAY).as_deref(),
            Some(words),
            "{name}"
        );
    }
}

#[test]
fn regression_birth_date_must_be_exactly_yyyy_mm_dd() {
    // `date.fromisoformat` accepts basic and week forms, so "20000101" was saved though documented YYYY-MM-DD.
    for value in [
        "20000101",
        "2000-W01-1",
        "2000W011",
        "2000-1-1",
        "٢٠٠٠-٠١-٠١",
        "2000-01-01T00",
    ] {
        assert!(field_error("birth_date", value, TODAY).is_some(), "{value}");
    }
}

#[test]
fn test_birth_date_with_a_day_that_does_not_exist_is_rejected() {
    assert!(field_error("birth_date", "2001-02-30", TODAY).is_some());
    assert!(field_error("birth_date", "0000-01-01", TODAY).is_some());
}

#[test]
fn regression_bandai_id_takes_ascii_digits_only() {
    // `str.isdigit` is true for superscripts like "²", so they passed as a BANDAI ID.
    for value in ["²", "12³", "١٢٣"] {
        assert!(field_error("bandai_id", value, TODAY).is_some(), "{value}");
    }
}

#[test]
fn unit_phone_and_chat_id_lengths_are_bounded() {
    assert!(field_error("phone", "12345", TODAY).is_some());
    assert!(field_error("phone", "+123456", TODAY).is_none());
    assert!(field_error("phone", "١٢٣٤٥٦", TODAY).is_none()); // Python's \d is any script's digits
    assert!(field_error("phone", &"1".repeat(21), TODAY).is_some());
    assert!(field_error("telegram_chat_id", &"1".repeat(20), TODAY).is_none());
    assert!(field_error("telegram_chat_id", &"1".repeat(21), TODAY).is_some());
    assert!(field_error("telegram_chat_id", "-", TODAY).is_some());
    assert!(field_error("telegram_chat_id", "١٢", TODAY).is_some());
}

#[test]
fn unit_an_email_needs_one_at_and_a_dot_inside_its_domain() {
    for bad in [
        "a@@b.c",
        "@b.c",
        "a@.c",
        "a@b.",
        "a@b c.d",
        "a b@c.d",
        "a@b.c@d.e",
        "a@b\u{a0}c.d",
    ] {
        assert!(field_error("email", bad, TODAY).is_some(), "{bad:?}");
    }
    for good in ["a@b.c", "a@b.c.d", "ü@é.ç", "a.b@c..d"] {
        assert!(field_error("email", good, TODAY).is_none(), "{good:?}");
    }
}

/// Any day from 1900-01-01 to `TODAY`, both included (Hypothesis's `st.dates(1900-01-01, TODAY)`); the two ends
/// are drawn as often as any other day, as Hypothesis tries its bounds.
fn past_day() -> impl Strategy<Value = Date> {
    let first = date(1900, 1, 1);
    let last = first.until(TODAY).unwrap().get_days();
    let any =
        (0..=last).prop_map(move |days| first.checked_add(jiff::Span::new().days(days)).unwrap());
    prop_oneof![Just(first), Just(TODAY), any]
}

/// Any text (`st.text(max_size=30)`): control characters and every whitespace `str.strip` removes included, and
/// digits wrapped in that whitespace, which pass once stripped.
fn any_text() -> impl Strategy<Value = String> {
    let blank = "[\\t\\n\\x0b\\x0c\\r\\x1c-\\x1f \\x85\\u{a0}\\u{2028}\\u{3000}]{0,3}";
    prop_oneof![
        "(?s).{0,30}",
        "[0-9 ]{0,10}",
        (blank, "[0-9]{0,10}", blank)
            .prop_map(|(before, digits, after)| format!("{before}{digits}{after}")),
    ]
}

#[test]
fn unit_both_ends_of_the_past_days_are_drawn() {
    let mut runner = proptest::test_runner::TestRunner::deterministic();
    let strategy = past_day();
    let drawn: Vec<Date> = (0..300)
        .map(|_| strategy.new_tree(&mut runner).unwrap().current())
        .collect();
    assert!(drawn.contains(&date(1900, 1, 1)) && drawn.contains(&TODAY));
    assert!(drawn.iter().all(|d| (date(1900, 1, 1)..=TODAY).contains(d)));
}

proptest! {
    #[test]
    fn property_any_past_date_in_iso_form_is_accepted(day in past_day()) {
        prop_assert!(field_error("birth_date", &day.to_string(), TODAY).is_none());
    }

    #[test]
    fn property_any_other_rendering_of_a_date_is_rejected(day in past_day()) {
        let basic = day.strftime("%Y%m%d").to_string();
        prop_assert!(field_error("birth_date", &basic, TODAY).is_some());
    }

    #[test]
    fn property_bandai_id_is_accepted_exactly_when_it_is_ascii_digits(text in any_text()) {
        let value = bounty_board_core::text::strip(&text);
        let ok = field_error("bandai_id", &text, TODAY).is_none();
        prop_assert_eq!(ok, value.is_empty() || value.chars().all(|c| c.is_ascii_digit()));
    }
}

#[test]
fn unit_bandai_id_wrapped_in_what_strip_removes_is_accepted() {
    for value in ["\t123\n", "\u{1c}0\u{1f}", " \u{85}42\u{a0}\u{2028}"] {
        assert!(
            field_error("bandai_id", value, TODAY).is_none(),
            "{value:?}"
        );
    }
    assert!(field_error("bandai_id", "1\t2", TODAY).is_some());
}
