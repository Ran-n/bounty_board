/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:02.237307
+ Revised: 	2026/12/23 04:18:07.900569
*/

//! The differential goldens (`scripts/goldens/a0.py` at tag `v1.0.0`): what the Python app computes over each
//! corpus, which the hand-ported rules must compute too, case for case.

use crate::dates::parse_date_range;
use crate::events::{EventPage, city_of, event_level, normalize, tournament_type};
use crate::money::Money;
use crate::period::parse_period;
use crate::pricing::{find_ticket_price, page_currency};
use crate::store_event_kinds::{alert_kind, store_event_kind, upgrade_alert_kinds};
use crate::text::casefold;
use crate::web_links::is_web_link;
use jiff::civil::Date;
use serde_json::{Map, Value, json};

fn golden(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("a golden that isn't JSON: {error}"))
}

fn object(value: &Value) -> &Map<String, Value> {
    let object = value
        .as_object()
        .unwrap_or_else(|| panic!("not an object: {value}"));
    assert!(!object.is_empty(), "a golden without cases");
    object
}

/// The cases of a golden list; none would test nothing.
fn cases(value: &Value) -> &[Value] {
    let cases = value
        .as_array()
        .unwrap_or_else(|| panic!("not a list: {value}"));
    assert!(!cases.is_empty(), "a golden without cases");
    cases
}

fn text(value: &Value) -> &str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("not a string: {value}"))
}

fn iso(date: Option<Date>) -> Value {
    date.map_or(Value::Null, |date| json!(date.to_string()))
}

#[test]
fn golden_dates_and_periods_read_as_python_reads_them() {
    let all = golden(include_str!("../../goldens/dates.json"));
    for case in cases(&all) {
        let said = text(&case["text"]);
        let range = parse_date_range(said).map_or(Value::Null, |r| {
            json!([iso(Some(r.start)), iso(Some(r.end))])
        });
        assert_eq!(range, case["range"], "range of {said:?}");
        let period =
            parse_period(said).map_or(Value::Null, |p| json!([iso(Some(p.start)), iso(p.end)]));
        assert_eq!(period, case["period"], "period of {said:?}");
    }
}

#[test]
fn golden_ticket_prices_are_picked_as_python_picks_them() {
    let golden = golden(include_str!("../../goldens/pricing.json"));
    for case in cases(&golden["prices"]) {
        let (said, hint) = (text(&case["text"]), text(&case["hint"]));
        let found = find_ticket_price(said, hint)
            .map_or(Value::Null, |m| json!([m.amount_minor, m.currency]));
        assert_eq!(found, case["money"], "{said:?} with {hint:?}");
    }
    for case in cases(&golden["labels"]) {
        let money = Money::new(
            case["money"][0].as_i64().unwrap_or_default(),
            text(&case["money"][1]),
        );
        assert_eq!(money.label(), text(&case["label"]));
    }
    for (html, currency) in object(&golden["page_currency"]) {
        assert_eq!(page_currency(html), text(currency), "{html}");
    }
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("not a list: {value}"))
        .iter()
        .map(|v| text(v).to_owned())
        .collect()
}

#[test]
fn golden_store_event_types_are_named_as_python_names_them() {
    let golden = golden(include_str!("../../goldens/store_event_kinds.json"));
    for (series, kind) in object(&golden["kinds"]) {
        assert_eq!(store_event_kind(series), text(kind), "{series:?}");
    }
    for (kind, listed) in object(&golden["alert_kinds"]) {
        assert_eq!(alert_kind(kind), text(listed), "{kind:?}");
    }
    for case in cases(&golden["upgrades"]) {
        let upgraded =
            upgrade_alert_kinds(&strings(&case["alert_kinds"]), &strings(&case["known"]));
        assert_eq!(upgraded, strings(&case["upgraded"]), "{case}");
    }
}

#[test]
fn golden_cities_types_levels_and_comparison_forms_are_python_s() {
    let golden = golden(include_str!("../../goldens/events.json"));
    for (venue, city) in object(&golden["city_of"]) {
        assert_eq!(city_of(venue), text(city), "{venue:?}");
    }
    for (title, kind) in object(&golden["tournament_type"]) {
        assert_eq!(tournament_type(title), text(kind), "{title:?}");
    }
    for case in cases(&golden["event_level"]) {
        let page = EventPage {
            url: "u".to_owned(),
            title: text(&case["title"]).to_owned(),
            kind: text(&case["kind"]).to_owned(),
            period: String::new(),
        };
        assert_eq!(event_level(&page), text(&case["level"]), "{case}");
    }
    for (said, normal) in object(&golden["normalize"]) {
        assert_eq!(normalize(said), text(normal), "{said:?}");
    }
}

#[test]
fn golden_web_links_are_judged_as_python_judges_them() {
    let golden = golden(include_str!("../../goldens/web_links.json"));
    for (url, link) in object(&golden) {
        assert_eq!(Value::Bool(is_web_link(url)), *link, "{url:?}");
    }
}

#[test]
fn golden_case_folding_is_python_s() {
    let golden = golden(include_str!("../../goldens/casefold.json"));
    for (said, folded) in object(&golden) {
        assert_eq!(casefold(said), text(folded), "{said:?}");
    }
}
