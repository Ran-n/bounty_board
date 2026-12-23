/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:05.594111
+ Revised: 	2026/12/23 04:18:08.409426
*/

//! The differential golden of the stores (`scripts/goldens/a3.py` at tag `v1.0.0`,
//! `goldens/store_event_fields.json`): each tracked field's stored form (the registration opening, on this PC's clock,
//! left out), the entry fee as shown, and stored values as shown in English, as the Python app computes them.

use crate::fields::{fee_text, shown_value_in, stored_fields};
use crate::store_events::StoreEvent;
use crate::testing::store_event;
use bounty_board_core::money::Money;
use bounty_board_i18n::Translator;
use jiff::civil::DateTime;
use jiff::tz::{Offset, TimeZone};
use serde_json::Value;

const GOLDEN: &str = include_str!("../../goldens/store_event_fields.json");

fn golden() -> Value {
    serde_json::from_str(GOLDEN).expect("the golden is JSON")
}

fn text(value: &Value) -> &str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("not a string: {value}"))
}

/// The zone Python names `name`: an IANA key, `UTC`, or `UTC+05:30` for a fixed offset.
fn zone(name: &str) -> TimeZone {
    let Some(offset) = name.strip_prefix("UTC").filter(|rest| !rest.is_empty()) else {
        return TimeZone::get(name).unwrap_or_else(|error| panic!("{name}: {error}"));
    };
    let (sign, hours, minutes) = (&offset[..1], &offset[1..3], &offset[4..6]);
    let seconds =
        (hours.parse::<i32>().expect("hours") * 60 + minutes.parse::<i32>().expect("minutes")) * 60;
    let seconds = if sign == "-" { -seconds } else { seconds };
    TimeZone::fixed(Offset::from_seconds(seconds).expect("an offset"))
}

fn event(input: &Value) -> StoreEvent {
    let wall: DateTime = text(&input["starts_at"][0]).parse().expect("a wall time");
    let fee = input["fee"]
        .as_array()
        .map(|fee| Money::new(fee[0].as_i64().expect("minor units"), text(&fee[1])));
    StoreEvent {
        starts_at: wall
            .to_zoned_datetime(zone(text(&input["starts_at"][1])))
            .expect("a start"),
        entry_fee: fee,
        capacity: input["capacity"].as_i64(),
        lottery: input["lottery"].as_bool().expect("lottery"),
        cancelled: input["cancelled"].as_bool().expect("cancelled"),
        address: text(&input["address"]).to_owned(),
        series: text(&input["series"]).to_owned(),
        ..store_event(101)
    }
}

#[test]
fn golden_stored_fields_and_fee_text() {
    let golden = golden();
    let (inputs, expected) = (
        golden["inputs"].as_array().expect("inputs"),
        golden["events"].as_array().expect("events"),
    );
    assert_eq!(inputs.len(), expected.len());
    assert!(!inputs.is_empty());
    for (input, want) in inputs.iter().zip(expected) {
        let event = event(input);
        for (name, stored) in stored_fields(&event) {
            if name != "registration_opens_at" {
                assert_eq!(stored, text(&want[name]), "{name} of {input}");
            }
        }
        assert_eq!(
            fee_text(event.entry_fee.as_ref()),
            text(&want["fee_text"]),
            "{input}"
        );
    }
}

#[test]
fn golden_shown_values() {
    let translator = Translator::bundled();
    translator.choose("en");
    let cases = golden()["shown"].as_array().expect("shown").clone();
    assert!(!cases.is_empty());
    for case in &cases {
        let (name, stored) = (text(&case["name"]), text(&case["stored"]));
        assert_eq!(
            shown_value_in(&translator, name, stored),
            text(&case["shown"]),
            "{case}"
        );
    }
}
