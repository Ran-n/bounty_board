/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:23.862301
+ Revised: 	2026/12/15 15:19:23.862301
*/

//! `tests/domain/test_phone_countries.py`.

use crate::phone_countries::{
    COUNTRY_ALIASES, PHONE_COUNTRIES, PhoneCountry, country_called, country_in_address,
    country_named, phone_country, search_phone_countries,
};
use bounty_board_core::text::casefold;
use proptest::prelude::*;
use std::collections::BTreeSet;

fn codes(found: &[&PhoneCountry]) -> BTreeSet<&'static str> {
    found.iter().map(|c| c.code).collect()
}

fn code_of(found: Option<&PhoneCountry>) -> Option<&'static str> {
    found.map(|c| c.code)
}

#[test]
fn test_countries_are_unique_upper_case_and_sorted_by_name() {
    let all: BTreeSet<&str> = PHONE_COUNTRIES.iter().map(|c| c.code).collect();
    assert_eq!(all.len(), PHONE_COUNTRIES.len());
    assert!(
        PHONE_COUNTRIES
            .iter()
            .all(|c| c.code.chars().count() == 2 && c.code.chars().all(|ch| ch.is_uppercase()))
    );
    let names: Vec<&str> = PHONE_COUNTRIES.iter().map(|c| c.name).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable(); // by code point, as Python's sorted()
    assert_eq!(names, sorted);
}

#[test]
fn test_lookup_ignores_case_and_spaces() {
    let spain = phone_country(" es ").unwrap_or_else(|| panic!("no Spain"));
    assert_eq!((spain.name, spain.dial_code().as_str()), ("Spain", "+34"));
}

#[test]
fn test_unknown_or_empty_country_is_none() {
    assert!(phone_country("").is_none() && phone_country("ZZ").is_none());
}

#[test]
fn test_lookup_by_name_ignores_case_accents_and_spaces() {
    assert_eq!(country_named(" spain "), phone_country("ES"));
    assert_eq!(country_named("Reunion"), phone_country("RE"));
}

#[test]
fn test_unknown_partial_or_empty_name_is_none() {
    for name in ["", "Spa", "ES"] {
        assert!(country_named(name).is_none(), "{name}");
    }
}

#[test]
fn test_country_names_are_unique_once_plain() {
    let found: BTreeSet<Option<&str>> = PHONE_COUNTRIES
        .iter()
        .map(|c| code_of(country_named(c.name)))
        .collect();
    assert_eq!(found.len(), PHONE_COUNTRIES.len());
}

#[test]
fn test_shared_dialling_codes_keep_one_entry_per_country() {
    let one: BTreeSet<&str> = PHONE_COUNTRIES
        .iter()
        .filter(|c| c.dial == 1)
        .map(|c| c.code)
        .collect();
    assert!(["US", "CA", "PR"].iter().all(|code| one.contains(code)));
}

#[test]
fn test_search_with_nothing_typed_lists_every_country() {
    let all: Vec<&PhoneCountry> = PHONE_COUNTRIES.iter().collect();
    assert_eq!(search_phone_countries("  "), all);
}

#[test]
fn test_search_matches_part_of_the_name_ignoring_case_and_accents() {
    let names: Vec<&str> = search_phone_countries("REUNI")
        .iter()
        .map(|c| c.name)
        .collect();
    assert_eq!(names, ["Réunion"]);
    assert!(
        search_phone_countries("fra")
            .iter()
            .any(|c| c.name == "France")
    );
}

#[test]
fn test_search_matches_the_exact_iso_code() {
    let gb = phone_country("GB").unwrap_or_else(|| panic!("no GB"));
    assert!(search_phone_countries("gb").contains(&gb));
}

#[test]
fn test_search_matches_the_start_of_the_dialling_code_with_or_without_plus() {
    assert_eq!(
        codes(&search_phone_countries("+34")),
        BTreeSet::from(["ES"])
    );
    let uk = codes(&search_phone_countries("44"));
    assert!(
        ["GB", "JE", "GG", "IM"]
            .iter()
            .all(|code| uk.contains(code))
    );
    let found = search_phone_countries("35");
    assert!(!found.is_empty() && found.iter().all(|c| c.dial.to_string().starts_with("35")));
}

#[test]
fn test_search_with_no_match_is_empty() {
    assert!(search_phone_countries("atlantis").is_empty());
}

#[test]
fn test_country_in_address_reads_the_last_part() {
    let cases = [
        ("IFA, N-340, Elx, Spain", "ES"),
        ("Baltiska Hallen, Malmö, sweden.", "SE"),
        (
            "Indiana Convention Center, Indianapolis, IN 46225, USA",
            "US",
        ),
        (
            "Lee Valley Athletics Centre, Meridian Way, London, UK",
            "GB",
        ),
        ("Dubai Outlet Mall, Dubai, United Arab Emirates", "AE"),
        ("Centro, Ciudad de México, México", "MX"),
    ];
    for (address, code) in cases {
        assert_eq!(
            code_of(country_in_address(address)),
            Some(code),
            "{address}"
        );
    }
}

#[test]
fn test_country_in_address_is_none_without_a_country_at_the_end() {
    let addresses = [
        "Osceola Heritage Park, Kissimmee, FL 34744",
        "ONE PIECE CARD GAME Official Shop Plano TX",
        "",
        "Spain Hall, Town",
    ];
    for address in addresses {
        assert!(country_in_address(address).is_none(), "{address}");
    }
}

/// world_regions kept its own alias table, so the two readers disagreed on "Czech Republic" and "UK".
#[test]
fn regression_country_called_reads_the_shared_aliases() {
    let cases = [
        ("Expo, Prague, Czech Republic", "CZ"),
        ("Jaarbeurs, Utrecht, Holland", "NL"),
        ("Hall, Seoul, Korea", "KR"),
        ("Hall, Abidjan, Ivory Coast", "CI"),
        ("Hall, Abidjan, Côte d'Ivoire", "CI"),
        ("Hall, Istanbul, Türkiye", "TR"),
        ("Hall, Manchester, Great Britain", "GB"),
        ("Hall, Austin, U.S.A.", "US"),
    ];
    for (address, code) in cases {
        assert_eq!(
            code_of(country_in_address(address)),
            Some(code),
            "{address}"
        );
        let last = address.rsplit(',').next().unwrap_or(address);
        assert_eq!(code_of(country_called(last)), Some(code), "{address}");
    }
}

proptest! {
    #[test]
    fn property_every_alias_points_at_a_listed_country_and_is_in_plain_form(
        at in 0..COUNTRY_ALIASES.len()
    ) {
        let (alias, code) = COUNTRY_ALIASES[at];
        prop_assert!(phone_country(code).is_some());
        prop_assert_eq!(alias, casefold(alias));
        prop_assert_eq!(country_called(&alias.to_uppercase()), phone_country(code));
    }
}

#[test]
fn unit_a_country_is_built_from_its_code_name_and_dial() {
    let built = crate::phone_countries::country("XX", "Nowhere", 999);
    assert_eq!((built.code, built.name, built.dial), ("XX", "Nowhere", 999));
}
