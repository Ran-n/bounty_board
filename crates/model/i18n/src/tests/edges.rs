/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:32:18.668148
+ Revised: 	2026/12/15 10:34:29.425749
*/

//! The edges the ported cases don't reach: the shared translator's free functions, malformed catalogs, odd date
//! tokens and the wording of each error.

use crate::{Moment, Translator, catalog, fill};
use jiff::civil::date;

#[test]
fn unit_the_free_functions_use_one_shared_translator() {
    // The only test that touches the shared translator, so no other one sees its language change.
    assert_eq!(crate::configure(Some("es_ES")), "es");
    assert_eq!(crate::system_language(), "es");
    assert_eq!(crate::choose(crate::SYSTEM), "es");
    assert_eq!(crate::language(), "es");
    assert!(std::ptr::eq(crate::shared(), crate::shared()));
    assert_eq!(crate::t("tab.tournaments"), "Torneos");
    assert_eq!(
        crate::t_with("filter.within_km", &[("km", &5)]),
        "A menos de 5 km"
    );
    assert_eq!(crate::tn("count.tournaments", 2, &[]), "2 torneos");
    assert_eq!(crate::label("region", "Atlantis"), "Atlantis");
    let moment = date(2026, 10, 3).at(9, 5, 0, 0);
    assert_eq!(
        crate::format_date(moment, "month_year").as_deref(),
        Ok("octubre de 2026")
    );
    assert_eq!(crate::decimal(1.5, 1), "1,5");
    crate::choose("en");
}

#[test]
fn unit_a_catalog_that_is_not_an_object_is_empty() {
    assert!(catalog::parse("xx", "[1, 2]").is_empty());
}

#[test]
fn unit_a_leaf_that_is_not_text_is_kept_as_written() {
    let parsed = catalog::parse("xx", r#"{"a": {"n": 3, "yes": true}}"#);
    assert_eq!(parsed.get("a.n").map(String::as_str), Some("3"));
    assert_eq!(parsed.get("a.yes").map(String::as_str), Some("true"));
}

#[test]
fn unit_odd_date_tokens_are_written_as_they_are() {
    let translator = Translator::from_sources([(
        "en",
        r#"{"date": {"odd": "%q %Y%", "clock": "%H:%M %e.%n"}}"#.to_owned(),
    )]);
    let day = Moment::from(date(2026, 10, 3));
    assert_eq!(
        translator.format_date(day, "odd").as_deref(),
        Ok("%q 2026%")
    );
    let moment = Moment::from(date(2026, 10, 3).at(21, 7, 0, 0));
    assert_eq!(
        translator.format_date(moment, "clock").as_deref(),
        Ok("21:07 3.10")
    );
}

#[test]
fn unit_each_error_says_what_is_wrong() {
    assert_eq!(
        fill::Unfilled::Missing("km".into()).to_string(),
        "no value for {km}"
    );
    assert_eq!(
        fill::Unfilled::StrayBrace.to_string(),
        "a brace without its pair"
    );
    assert_eq!(
        fill::fill("{a{b}", &[("a", &1)]),
        Err(fill::Unfilled::StrayBrace)
    );
    assert_eq!(fill::placeholders("{{x}} {a} {b"), ["a"]);
}
