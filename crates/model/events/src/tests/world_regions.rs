/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:32.741028
+ Revised: 	2026/12/15 16:23:24.328433
*/

//! `tests/domain/test_world_regions.py`.

use crate::world_regions::{OTHER_REGION, REGION_COUNTRIES, is_us_state, region_of};
use proptest::prelude::*;

/// Every (code, region) the regions cover, the codes that are also US states left out.
fn codes_not_states() -> Vec<(&'static str, &'static str)> {
    REGION_COUNTRIES
        .iter()
        .flat_map(|(region, codes)| codes.split(' ').map(move |code| (code, *region)))
        .filter(|(code, _)| !is_us_state(code))
        .collect()
}

fn regions() -> Vec<&'static str> {
    REGION_COUNTRIES
        .iter()
        .map(|(region, _)| *region)
        .chain([OTHER_REGION])
        .collect()
}

#[test]
fn test_region_from_the_country_or_postal_code() {
    let cases = [
        (
            "The Concourse Convention Center, Dubai Outlet Mall, Dubai, United Arab Emirates",
            "Middle East",
        ),
        ("Messe Essen, Messeplatz 1, 45131 Essen, Germany", "Europe"),
        ("Jaarbeurs Utrecht, Utrecht, netherlands.", "Europe"),
        (
            "Orange County Convention Center, 9800 International Dr, Orlando, FL 32819",
            "North America",
        ),
        (
            "ExCel London Hall 1-11, Royal Victoria Dock, 1 Western Gateway, London E16 1XL",
            "Europe",
        ),
        ("Somewhere, Toronto, Canada", "North America"),
        ("Centro, Ciudad de México, Mexico", "Latin America"),
        ("Darling Harbour, Sydney, Australia", "Oceania"),
        ("Hall 2, Birmingham, UK", "Europe"),
        ("Booth 5, Riyadh, Saudi Arabia", "Middle East"),
    ];
    for (address, region) in cases {
        assert_eq!(region_of(address), region, "{address}");
    }
}

#[test]
fn test_unknown_or_uncovered_countries_are_other() {
    for address in [
        "",
        "  ,  ",
        "Parc des Expositions, 75015 Paris",
        "Tokyo Big Sight, Japan",
    ] {
        assert_eq!(region_of(address), OTHER_REGION, "{address}");
    }
}

/// "Prague, Czech Republic" was Other (only "Czechia" was known), and so was a bare country code such as
/// "Madrid, ES".
#[test]
fn regression_alias_countries_and_iso_codes_are_not_read_as_other_or_us_states() {
    let cases = [
        ("Expo, Prague, Czech Republic", "Europe"),
        ("Jaarbeurs, Utrecht, Holland", "Europe"),
        ("Hall, Istanbul, Türkiye", "Europe"),
        ("Hall, Istanbul, Turkey", "Europe"),
        ("Messe, Berlin, Germany", "Europe"),
        ("Hall, Madrid, ES", "Europe"),
        ("Hall, Lisbon, PT", "Europe"),
        ("Hall, Dublin, IE", "Europe"),
        ("Hall, Manchester, Great Britain", "Europe"),
        ("Hall, Austin, USA", "North America"),
        ("Hall, Austin, US", "North America"),
        ("Hall, Seoul, Korea", OTHER_REGION),
        ("Hall, Abidjan, Ivory Coast", OTHER_REGION),
    ];
    for (address, region) in cases {
        assert_eq!(region_of(address), region, "{address}");
    }
}

#[test]
fn test_us_states_are_still_read_when_us_shaped() {
    let addresses = [
        "Hall, Austin, TX",
        "Hall, Orlando, FL",
        "Hall, Orlando, FL 32819",
        "Shop Plano TX",
        "Hall, Dover, DE 19901",
        "3333 Buford Dr, Buford, GA",
        "Convention Center, Indianapolis, IN",
        "Fairplex, Pomona, CA",
    ];
    for address in addresses {
        assert_eq!(region_of(address), "North America", "{address}");
    }
}

proptest! {
    /// A code that is also a US state is the state (see `test_us_states_are_still_read_when_us_shaped`).
    #[test]
    fn property_a_trailing_iso_code_gives_that_countrys_region(
        at in 0..codes_not_states().len(),
        city in "[a-zA-Z ]{0,20}",
    ) {
        let (code, region) = codes_not_states()[at];
        let city = if city.trim().is_empty() { "Town" } else { city.trim() };
        prop_assert_eq!(region_of(&format!("{city}, {code}")), region);
    }

    #[test]
    fn property_region_of_never_raises_and_always_names_a_region(
        chars in proptest::collection::vec(any::<char>(), 0..=80)
    ) {
        // any 80 characters, control characters included (Hypothesis' `st.text(max_size=80)`)
        let address: String = chars.into_iter().collect();
        prop_assert!(regions().contains(&region_of(&address)));
    }
}

/// "." left an empty last part after the dot was stripped, and `rsplit()[-1]` raised IndexError.
#[test]
fn regression_a_last_part_of_only_dots_does_not_crash() {
    for address in [".", "Hall, ..", " . , ."] {
        assert_eq!(region_of(address), OTHER_REGION, "{address:?}");
    }
}
