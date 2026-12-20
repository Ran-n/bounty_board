/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:02.600549
+ Revised: 	2026/12/20 02:48:22.319944
*/

//! Python's string rules as ported (`text.rs`), and the store event types (`domain/store_event_kinds.py`, tested
//! in the Python suite through the settings and the store events).

use crate::python::numbers::parse_int;
use crate::store_event_kinds::{
    ALL_STORE_EVENT_KINDS, KINDS_KNOWN_UNTIL_0_18, OTHER_KIND, alert_kind, store_event_kind,
    store_event_kinds, upgrade_alert_kinds,
};
use crate::text::{casefold, decimal_value, is_digit, is_space, single_spaced, strip};

#[test]
fn unit_python_whitespace_digits_and_case_folding() {
    assert_eq!(single_spaced("\u{1c} a\u{a0}\u{3000}b \t"), "a b");
    assert!(is_space('\u{1f}') && !is_space('\u{200b}'));
    assert_eq!(strip("\u{85} x \u{2029}"), "x");
    assert_eq!(casefold("Straße ΣΑΣ ﬁ"), "strasse σασ fi");
    assert!(is_digit('²') && is_digit('٣') && !is_digit('x') && !is_digit('\u{10ffff}'));
    assert_eq!(
        (decimal_value('７'), decimal_value('²'), decimal_value('/')),
        (Some(7), None, None)
    );
    assert_eq!(parse_int("٢٠٢٦"), Some(2026));
    assert_eq!(
        (
            parse_int(""),
            parse_int("1x"),
            parse_int("99999999999999999999")
        ),
        (None, None, None)
    );
}

#[test]
fn unit_a_series_title_gives_its_type_or_names_one() {
    let cases = [
        ("Pirates Party 2026 Vol.3", "Pirates Party"),
        (
            "ONE PIECE CARD GAME Standard Battle [October 2026]",
            "Store Tournament",
        ),
        ("Girls Cup 2026 Vol.1", "Girls Cup"),
        (
            "Sunday League (Season 2) Oct-Dec [EU] - OP",
            "Sunday League",
        ),
        ("[Official Shop] 2026", OTHER_KIND),
        ("Heroines Battle for Stores", "Heroines Battle"),
    ];
    for (series, kind) in cases {
        assert_eq!(store_event_kind(series), kind, "{series}");
    }
    assert_eq!(
        (alert_kind("Girls Cup"), alert_kind("Treasure Cup")),
        (OTHER_KIND, "Treasure Cup")
    );
}

#[test]
fn unit_the_types_present_are_known_ones_then_named_ones_then_other() {
    let kinds = [
        "Other",
        "zeta Cup",
        "Pre-release",
        "Alpha Cup",
        "Store Tournament",
        "zeta Cup",
    ];
    let expected = [
        "Store Tournament",
        "Pre-release",
        "Alpha Cup",
        "zeta Cup",
        "Other",
    ];
    assert_eq!(store_event_kinds(kinds), expected);
    assert!(store_event_kinds([]).is_empty());
}

#[test]
fn unit_types_learnt_since_a_file_was_saved_follow_its_other() {
    let with_other = upgrade_alert_kinds(
        &["Other", "Old Kind", "Pre-release"],
        &KINDS_KNOWN_UNTIL_0_18,
    );
    assert_eq!(
        with_other,
        ["Pre-release", "Heroines Battle", "Other", "Old Kind"]
    );
    let without = upgrade_alert_kinds(&["Treasure Cup"], &KINDS_KNOWN_UNTIL_0_18);
    assert_eq!(without, ["Treasure Cup"]);
    let all = upgrade_alert_kinds(&ALL_STORE_EVENT_KINDS, &ALL_STORE_EVENT_KINDS);
    assert_eq!(all, ALL_STORE_EVENT_KINDS);
}
