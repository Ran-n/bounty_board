/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.677032
+ Revised: 	2026/12/20 01:12:06.174615
*/

//! The events the account has entered, from TCG+'s entry list, page by page.

use super::fake::{FakeApi, ok};
use super::{TOKEN, account};
use crate::account::{ENTRIES_PAGE, MAX_ENTRY_PAGES};
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_entries::TcgPlusAccountApi;
use bounty_board_http::testing::Reply;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// The entry list's page that `offset` starts, of `total` entries numbered from 0.
fn page(seen: &bounty_board_http::testing::Seen, total: i64, count: i64) -> Reply {
    let offset: i64 = seen.param("offset").unwrap().parse().unwrap();
    let events: Vec<Value> = (offset..(offset + count).min(total))
        .map(|id| json!({"id": id}))
        .collect();
    ok(json!({"events": events, "total": total}))
}

#[test]
fn test_entered_reads_every_page() {
    let api = FakeApi::new();
    api.on_with("GET", "/user/my/event", |seen| {
        page(seen, 150, ENTRIES_PAGE)
    });
    assert_eq!(
        account(&api).entered(TOKEN).unwrap(),
        (0..150).collect::<BTreeSet<i64>>()
    );
    let calls = api.calls("GET", "/user/my/event");
    assert_eq!(calls.len(), 2);
    assert_eq!(
        calls.last().unwrap().param("selected_tab").as_deref(),
        Some("1")
    );
}

#[test]
fn test_entered_prefers_event_id_over_the_entry_id() {
    let api = FakeApi::new();
    let events = json!([{"id": 1, "event_id": 77}, {"id": 78}, {"name": "broken"}, "odd"]);
    api.on(
        "GET",
        "/user/my/event",
        ok(json!({"events": events, "total": 4})),
    );
    assert_eq!(
        account(&api).entered(TOKEN).unwrap(),
        BTreeSet::from([77, 78])
    );
}

#[test]
fn test_entered_with_none() {
    let api = FakeApi::new();
    api.on(
        "GET",
        "/user/my/event",
        ok(json!({"events": [], "total": 0})),
    );
    assert!(account(&api).entered(TOKEN).unwrap().is_empty());
}

#[test]
fn test_entered_without_a_list_is_a_layout_error() {
    let api = FakeApi::new();
    api.on("GET", "/user/my/event", ok(json!({"total": 0})));
    assert!(matches!(
        account(&api).entered(TOKEN),
        Err(SourceError::Layout(_))
    ));
}

#[test]
fn test_entered_stops_after_the_page_limit_and_says_so() {
    let api = FakeApi::new();
    api.on_with("GET", "/user/my/event", |seen| {
        page(seen, 100_000, ENTRIES_PAGE)
    });
    let (entered, logged) = logs_at(tracing::Level::WARN, || {
        account(&api).entered(TOKEN).unwrap()
    });
    let pages = usize::try_from(MAX_ENTRY_PAGES).unwrap();
    assert_eq!(api.calls("GET", "/user/my/event").len(), pages);
    assert_eq!(
        entered.len(),
        pages * usize::try_from(ENTRIES_PAGE).unwrap()
    );
    assert!(logged.contains("more than"), "{logged}");
}
