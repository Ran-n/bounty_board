/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:34.563815
+ Revised: 	2026/12/15 15:19:34.563815
*/

//! The world region of a venue address, for pages that list one venue without a region header.
//!
//! Tournament pages group their events under region headings (Europe, North America, ...); single-venue pages
//! (conventions, BANDAI CARD GAMES Fest) don't, so the region is inferred from the country the address ends with.
//! The regions are the ones the official English site covers. Addresses without a known country get
//! [`OTHER_REGION`], except US ("Orlando, FL 32819", "Shop Plano TX") and UK ("London E16 1XL") ones, recognised
//! by their state or postal codes.

use crate::phone_countries::{country_called, phone_country};
use bounty_board_core::text::{split_whitespace, strip};
use regex::Regex;
use std::sync::LazyLock;

pub const OTHER_REGION: &str = "Other";

/// ISO 3166-1 alpha-2 codes of each region's countries, space-separated.
pub const REGION_COUNTRIES: [(&str, &str); 5] = [
    ("North America", "US CA PR"),
    (
        "Latin America",
        "MX GT BZ SV HN NI CR PA CU DO HT JM TT BS BB AR BO BR CL CO EC GY PY PE SR UY VE",
    ),
    ("Oceania", "AU NZ FJ PG NC PF GU"),
    ("Middle East", "AE SA QA KW BH OM JO LB IL PS IQ EG YE"),
    (
        "Europe",
        "AD AL AT BA BE BG BY CH CY CZ DE DK EE ES FI FO FR GB GI GR HR HU IE IS IT LI LT LU LV MC MD ME MK MT \
         NL NO PL PT RO RS SE SI SK SM TR UA VA XK",
    ),
];

/// Postal abbreviations ("Official Shop Plano TX"); matched case-sensitively, as the last word only.
pub const US_STATES: &str = "AL AK AZ AR CA CO CT DE DC FL GA HI ID IL IN IA KS KY LA ME MD MA MI MN MS MO MT \
                             NE NV NH NJ NM NY NC ND OH OK OR PA RI SC SD TN TX UT VT VA WA WV WI WY";

static US_STATE_ZIP: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"\b[A-Z]{2}\s+\d{5}(?:-\d{4})?$"));
static ISO_CODE: LazyLock<Regex> = LazyLock::new(|| compiled(r"^[A-Z]{2}$"));
static UK_POSTCODE: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"\b[A-Z]{1,2}\d[A-Z\d]?\s+\d[A-Z]{2}$"));

fn compiled(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap_or_else(|error| panic!("bad pattern {pattern}: {error}"))
}

/// The region of a country's ISO code; `None` for a country no region covers.
pub fn region_of_code(code: &str) -> Option<&'static str> {
    REGION_COUNTRIES
        .iter()
        .find(|(_, codes)| codes.split(' ').any(|known| known == code))
        .map(|(region, _)| *region)
}

/// Whether `word` is a US state's postal abbreviation.
pub fn is_us_state(word: &str) -> bool {
    US_STATES.split_whitespace().any(|state| state == word)
}

/// World region of `address` from its last part ("..., Dubai, United Arab Emirates" → "Middle East").
pub fn region_of(address: &str) -> &'static str {
    let parts: Vec<&str> = address
        .split(',')
        .map(|part| strip(strip(part).trim_end_matches('.')))
        .filter(|part| !part.is_empty())
        .collect();
    let Some(last) = parts.last().copied() else {
        return OTHER_REGION;
    };
    let last_word = split_whitespace(last).last().unwrap_or(last);
    if US_STATE_ZIP.is_match(last) || is_us_state(last_word) {
        // The site writes US venues "Buford, GA" and spells other countries out, so a code that is both a state
        // and a country (GA Gabon, IN India, CA Canada, DE Germany) is the state.
        return "North America";
    }
    if ISO_CODE.is_match(last)
        && let Some(country) = phone_country(last)
    {
        return region_of_code(country.code).unwrap_or(OTHER_REGION);
    }
    if UK_POSTCODE.is_match(last) {
        return "Europe";
    }
    country_called(last)
        .and_then(|country| region_of_code(country.code))
        .unwrap_or(OTHER_REGION)
}
