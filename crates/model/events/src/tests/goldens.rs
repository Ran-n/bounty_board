/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:21.894730
+ Revised: 	2026/12/23 04:18:07.964251
*/

//! The differential goldens (`scripts/goldens/a2.py` at tag `v1.0.0`): what the Python app computes over each
//! corpus, which the hand-ported rules must compute too, case for case.

use crate::phone_countries::{
    COUNTRY_ALIASES, PHONE_COUNTRIES, PhoneCountry, country_called, country_in_address,
    country_named, phone_country, search_phone_countries,
};
use crate::prizes::{PrizePicture, PrizeTier, cover, describe, headline, pictures_for, unmatched};
use crate::registration::{find_registration_note, parse_registration_opening};
use crate::world_regions::region_of;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde_json::{Map, Value, json};

fn golden(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("a golden that isn't JSON: {error}"))
}

fn cases(value: &Value) -> &[Value] {
    let cases = value
        .as_array()
        .unwrap_or_else(|| panic!("not a list: {value}"));
    assert!(!cases.is_empty(), "a golden without cases");
    cases
}

fn object(value: &Value) -> &Map<String, Value> {
    let object = value
        .as_object()
        .unwrap_or_else(|| panic!("not an object: {value}"));
    assert!(!object.is_empty(), "a golden without cases");
    object
}

fn text(value: &Value) -> &str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("not a string: {value}"))
}

fn texts(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("not a list: {value}"))
        .iter()
        .map(text)
        .collect()
}

fn day(value: &Value) -> Option<Date> {
    value
        .as_str()
        .map(|iso| iso.parse().unwrap_or_else(|error| panic!("{iso}: {error}")))
}

#[test]
fn golden_registration_openings_read_as_python_reads_them() {
    let all = golden(include_str!("../../goldens/registration.json"));
    for case in cases(&all["opens"]) {
        let note = text(&case["note"]);
        let today = day(&case["today"]).unwrap_or_else(|| panic!("no day of reading"));
        let found = parse_registration_opening(note, day(&case["event"]), today);
        let written = found.map(|moment| {
            TimeZone::UTC
                .to_datetime(moment)
                .strftime("%Y-%m-%dT%H:%M:%S+00:00")
                .to_string()
        });
        assert_eq!(json!(written), case["opens"], "{note:?} {case}");
    }
    for case in cases(&all["notes"]) {
        let lines = texts(&case["lines"]);
        assert_eq!(
            find_registration_note(&lines),
            text(&case["note"]),
            "{lines:?}"
        );
    }
}

fn code(found: Option<&PhoneCountry>) -> Value {
    json!(found.map(|country| country.code))
}

#[test]
fn golden_the_phone_countries_are_pythons() {
    let all = golden(include_str!("../../goldens/regions.json"));
    let table: Vec<Value> = PHONE_COUNTRIES
        .iter()
        .map(|c| json!([c.code, c.name, c.dial]))
        .collect();
    assert_eq!(Value::Array(table), all["countries"]);
    let aliases: Map<String, Value> = COUNTRY_ALIASES
        .iter()
        .map(|(alias, code)| ((*alias).to_owned(), json!(code)))
        .collect();
    assert_eq!(&aliases, object(&all["aliases"]));
}

#[test]
fn golden_addresses_are_read_as_python_reads_them() {
    let all = golden(include_str!("../../goldens/regions.json"));
    for case in cases(&all["addresses"]) {
        let address = text(&case["address"]);
        assert_eq!(
            json!(region_of(address)),
            case["region"],
            "region of {address:?}"
        );
        assert_eq!(
            code(country_in_address(address)),
            case["in_address"],
            "{address:?}"
        );
        assert_eq!(code(country_called(address)), case["called"], "{address:?}");
        assert_eq!(code(country_named(address)), case["named"], "{address:?}");
        assert_eq!(code(phone_country(address)), case["phone"], "{address:?}");
    }
    for (query, codes) in object(&all["search"]) {
        let found: Vec<&str> = search_phone_countries(query)
            .iter()
            .map(|c| c.code)
            .collect();
        assert_eq!(json!(found), *codes, "search {query:?}");
    }
}

#[test]
fn golden_prize_items_find_their_pictures_as_in_python() {
    let all = golden(include_str!("../../goldens/prizes.json"));
    let items = texts(&all["items"]);
    let gallery: Vec<PrizePicture> = texts(&all["captions"])
        .into_iter()
        .enumerate()
        .map(|(at, caption)| PrizePicture::new(caption, &[&format!("{at}.webp")]))
        .collect();
    let table = [
        PrizeTier::new("Top 8", &items[..5]),
        PrizeTier::new("Champion", &items[5..]),
    ];
    for (item, urls) in object(&all["pictures_for"]) {
        assert_eq!(json!(pictures_for(item, &gallery)), *urls, "{item:?}");
    }
    let left: Vec<String> = unmatched(&table, &gallery)
        .into_iter()
        .map(|picture| picture.caption)
        .collect();
    assert_eq!(json!(left), all["unmatched"]);
    assert_eq!(json!(cover(&table, &gallery)), all["cover"]);
    assert_eq!(json!(describe(&table)), all["describe"]);
    assert_eq!(json!(headline(&table)), all["headline"]);
}
