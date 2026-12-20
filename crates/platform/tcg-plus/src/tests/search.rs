/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:07.395448
+ Revised: 	2026/12/20 01:12:14.450001
*/

//! `tests/adapters/tcg_plus/test_tcg_plus.py`: reading the event list JSON, and the paged, radius-limited search
//! against a local TCG+ (respx in Python).

use super::{client, fixture};
use crate::parser::{parse_event, parse_event_list};
use crate::source::{EVENT_LIST_PATH, MAX_PAGES, PAGE_SIZE, TcgPlusEvents};
use bounty_board_core::failures::SourceError;
use bounty_board_core::geo::Coordinates;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::money::Money;
use bounty_board_http::testing::{Reply, Server};
use bounty_board_stores::testing::{in_madrid, utc};
use bounty_board_stores::{StoreEventSource, StoreSearch};
use jiff::civil::{DateTime, date};
use serde_json::{Value, json};

pub(super) const PATH: &str = "/api/user/event/list";

pub(super) fn search(radius_km: i64) -> StoreSearch {
    StoreSearch {
        centre: Coordinates::new(42.2406, -8.7207),
        radius_km,
        first_day: date(2026, 10, 6),
        last_day: date(2026, 12, 5),
    }
}

/// The search on a local server answering with `handler`.
pub(super) fn tcg(server: &Server) -> TcgPlusEvents {
    assert_eq!(format!("/api{EVENT_LIST_PATH}"), PATH);
    TcgPlusEvents::at(client(), &server.url(PATH))
}

pub(super) fn raw(overrides: Value) -> Value {
    let mut base = json!({
        "id": 1,
        "organizer_id": 2,
        "organizer_name": "Store",
        "start_datetime": "2026-10-10T17:00:00",
        "timezone": "Europe/Madrid",
    });
    for (key, value) in overrides.as_object().expect("an object") {
        base[key] = value.clone();
    }
    base
}

pub(super) fn page(events: Vec<Value>, total: i64) -> Value {
    json!({"success": {"event_list": events, "total": total}})
}

#[test]
fn test_parses_a_first_come_event() {
    let (events, total) = parse_event_list(&fixture("tcg_plus_events.json")).expect("a page");
    assert_eq!(total, 4);
    let e = &events[0];
    assert_eq!(
        (e.id, e.store_id, e.store_name.as_str()),
        (7566069, 7616, "Dragon Cards")
    );
    assert_eq!(
        e.starts_at,
        in_madrid(DateTime::constant(2026, 10, 10, 17, 0, 0, 0))
    );
    assert_eq!(e.starts_at.offset().seconds(), 2 * 3600);
    assert_eq!(e.address, "Rúa do Príncipe 1, 36202 Vigo");
    assert_eq!(e.coordinates, Some(Coordinates::new(42.2310, -8.7120)));
    assert_eq!(e.entry_fee, Some(Money::new(700, "EUR")));
    assert!(e.capacity == Some(16) && !e.lottery && !e.cancelled);
    assert_eq!(
        e.registration_opens_at,
        Some(utc(DateTime::constant(2026, 9, 18, 14, 0, 0, 0)))
    );
    assert_eq!(
        e.listed_at,
        Some(utc(DateTime::constant(2026, 9, 3, 18, 7, 45, 0)))
    );
    assert_eq!(e.store_link, "https://www.instagram.com/dragon_cards");
    assert_eq!(e.series, "[October 2026] OP Store Tournament Event");
}

#[test]
fn test_parses_a_lottery_event_with_hidden_capacity() {
    let e = parse_event_list(&fixture("tcg_plus_events.json"))
        .expect("a page")
        .0[1]
        .clone();
    assert!(e.lottery && e.cancelled && e.capacity.is_none());
    assert_eq!(
        e.coordinates,
        Some(Coordinates::new(42.4300, -8.6440)),
        "place_geo when event_place_geo is missing"
    );
    assert_eq!(e.entry_fee, Some(Money::new(1250, "EUR")), "€ read as EUR");
    assert_eq!(e.address, "Rua Michelena 5, Pontevedra");
    assert!(e.registration_opens_at.is_none());
    assert_eq!(
        e.store_link, "https://hobbyport.test",
        "the website wins over social media"
    );
}

#[test]
fn test_skips_online_and_unreadable_events() {
    let (parsed, logs) = logs_at(tracing::Level::WARN, || {
        parse_event_list(&fixture("tcg_plus_events.json"))
    });
    let ids: Vec<i64> = parsed.expect("a page").0.iter().map(|e| e.id).collect();
    assert_eq!(ids, [7566069, 7803030]);
    assert!(
        logs.contains("skipped unreadable TCG+ event 7000002"),
        "{logs}"
    );
}

#[test]
fn test_unusable_coordinates_are_left_out() {
    let geos = [
        json!(null),
        json!({}),
        json!({"x": "?", "y": 1}),
        json!({"x": 0, "y": 0}),
        json!({"x": 95, "y": 1}),
    ];
    for geo in geos {
        let event = parse_event(&raw(json!({"event_place_geo": geo})))
            .expect("readable")
            .expect("an event");
        assert!(event.coordinates.is_none(), "{geo}");
    }
}

#[test]
fn test_entry_fee() {
    let cases = [
        ("0.000", "EUR", Some(Money::new(0, "EUR"))),
        ("5", "gbp", Some(Money::new(500, "GBP"))),
        ("", "EUR", None),
        ("5", "", None),
        ("free", "EUR", None),
        ("-5", "EUR", None),
    ];
    for (amount, currency, fee) in cases {
        let raw = raw(json!({"entryFee": amount, "entry_fee_currency_code": currency}));
        let event = parse_event(&raw).expect("readable").expect("an event");
        assert_eq!(event.entry_fee, fee, "{amount} {currency}");
    }
}

#[test]
fn test_missing_capacity_is_unknown() {
    let event = parse_event(&raw(json!({"max_join_count": 0})))
        .expect("readable")
        .expect("an event");
    assert!(event.capacity.is_none());
}

#[test]
fn test_unexpected_response_shape_is_an_error() {
    let payloads = [
        json!({}),
        json!({"success": {}}),
        json!({"success": {"event_list": {}}}),
        json!([]),
        json!({"success": null}),
    ];
    for payload in payloads {
        assert!(parse_event_list(&payload).is_err(), "{payload}");
    }
}

#[test]
fn test_search_sends_the_area_and_dates() {
    let payload = fixture("tcg_plus_events.json");
    let server = Server::start(move |_| Reply::new(200, payload.to_string()));
    let listing = tcg(&server).search(&search(20)).expect("a listing");
    assert!(listing.complete);
    assert_eq!(
        listing.events.iter().map(|e| e.id).collect::<Vec<_>>(),
        [7566069, 7803030]
    );
    let asked = &server.requests()[0];
    let param = |name: &str| asked.param(name).unwrap_or_else(|| panic!("no {name}"));
    assert_eq!(
        (param("game_title_id"), param("distance")),
        ("4".into(), "20".into())
    );
    assert_eq!(
        (param("current_lat"), param("current_lng")),
        ("42.2406".into(), "-8.7207".into())
    );
    assert_eq!(
        (param("start_date"), param("end_date")),
        ("2026-10-06".into(), "2026-12-05".into())
    );
    assert_eq!(
        (param("offset"), param("limit")),
        ("0".into(), PAGE_SIZE.to_string())
    );
}

#[test]
fn test_search_reads_every_page() {
    let server = Server::start(|seen| {
        let offset: i64 = seen
            .param("offset")
            .expect("an offset")
            .parse()
            .expect("a number");
        Reply::new(
            200,
            page(vec![raw(json!({"id": offset + 1}))], PAGE_SIZE + 1).to_string(),
        )
    });
    let listing = tcg(&server).search(&search(25)).expect("a listing");
    assert_eq!(server.count(PATH), 2);
    let mut ids: Vec<i64> = listing.events.iter().map(|e| e.id).collect();
    ids.sort_unstable();
    assert_eq!(ids, [1, PAGE_SIZE + 1]);
    assert!(listing.complete);
}

#[test]
fn test_search_stops_after_max_pages_and_says_so() {
    let server =
        Server::start(|_| Reply::new(200, page(vec![raw(json!({}))], 1_000_000).to_string()));
    let (listing, logs) = logs_at(tracing::Level::WARN, || tcg(&server).search(&search(25)));
    assert_eq!(
        server.count(PATH),
        usize::try_from(MAX_PAGES).expect("a count")
    );
    assert!(!listing.expect("a listing").complete);
    assert!(logs.contains("more than"), "{logs}");
}

#[test]
fn test_search_sends_the_radius_asked_for_not_just_the_websites_choices() {
    for radius in [1, 30, 80, 500] {
        let server = Server::start(|_| Reply::new(200, page(Vec::new(), 0).to_string()));
        tcg(&server).search(&search(radius)).expect("a listing");
        assert_eq!(
            server.requests()[0].param("distance"),
            Some(radius.to_string())
        );
    }
}

#[test]
fn test_not_json_is_a_layout_error() {
    let server = Server::start(|_| Reply::new(200, "<html>maintenance</html>"));
    let error = tcg(&server).search(&search(25)).expect_err("not JSON");
    assert!(matches!(error, SourceError::Layout(_)));
    assert!(
        error.to_string().starts_with("TCG+ event search"),
        "{error}"
    );
}

#[test]
fn test_blocked_request_is_a_fetch_error() {
    let server = Server::start(|_| Reply::new(403, "Forbidden"));
    let error = tcg(&server).search(&search(25)).expect_err("blocked");
    assert!(matches!(error, SourceError::Unreachable(_)), "{error:?}");
    assert!(error.to_string().contains("HTTP 403"), "{error}");
}

#[test]
fn unit_a_later_page_repeating_an_event_keeps_its_first_place_with_the_later_copy() {
    let server = Server::start(|seen| {
        let first = seen.param("offset").as_deref() == Some("0");
        let events = if first {
            vec![raw(json!({"id": 1})), raw(json!({"id": 2}))]
        } else {
            vec![raw(json!({"id": 1, "organizer_name": "Later"}))]
        };
        Reply::new(200, page(events, PAGE_SIZE + 1).to_string())
    });
    let events = tcg(&server).search(&search(25)).expect("a listing").events;
    let read: Vec<(i64, &str)> = events
        .iter()
        .map(|e| (e.id, e.store_name.as_str()))
        .collect();
    assert_eq!(read, [(1, "Later"), (2, "Store")]);
}

#[test]
fn unit_the_real_search_asks_tcg_plus() {
    let events = TcgPlusEvents::new(client());
    assert_eq!(
        events.url,
        "https://api.bandai-tcg-plus.com/api/user/event/list"
    );
}
