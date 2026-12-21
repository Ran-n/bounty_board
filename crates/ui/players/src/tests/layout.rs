/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:43:35.277312
+ Revised: 	2026/12/20 15:43:36.356708
*/

//! Where everything is on a card, and what it is called.

use super::{
    clicked::{card, place},
    pages::Found,
};
use serde_json::{Value, json};

/// The boxes of the fields in their two rows; the country's starts with its picker, the phone's has it inside.
const ROWS: [[&str; 4]; 2] = [
    ["first-name", "last-name", "username", "bandai-id"],
    ["email", "phone", "country", "birth-date"],
];

/// The fields' labels and the switches' are the ones Python had, in its order.
fn assert_labels(card: &Value) {
    let labels = |names: [&str; 4]| names.map(|name| card["fields"][name]["label"].clone());
    let first = ["first_name", "last_name", "username", "bandai_id"];
    assert_eq!(
        labels(first),
        ["First name", "Last name", "Username", "Player ID"]
    );
    let second = ["email", "phone", "country", "birth_date"];
    assert_eq!(
        labels(second),
        ["Email", "Phone", "Country", "Date of birth"]
    );
    let channels = ["email_alerts", "telegram_alerts"].map(|name| {
        let channel = &card["alerts"]["channels"][name];
        json!([channel["label"], channel["field"]["label"]])
    });
    let expected = [
        json!(["Email alerts", "Alert email"]),
        json!(["Telegram alerts", "Telegram chat ID"]),
    ];
    assert_eq!(channels, expected);
}

#[test]
fn test_fields_sit_in_two_rows_of_four_then_the_alerts_row() {
    let app = Found::Everything.open();
    let state = app.state();
    let at = |name: &str| place(&state, &format!("player-1-{name}"));
    for row in ROWS {
        let boxes = row.map(at);
        for pair in boxes.windows(2) {
            assert!((pair[0].top - pair[1].top).abs() < 1.0, "{row:?}");
            assert!(pair[0].left < pair[1].left, "{row:?}");
        }
    }
    let [first, second] = ROWS.map(|row| at(row[0]));
    assert!(first.top + first.height < second.top);
    let width = first.width;
    for name in ["last-name", "username", "bandai-id", "email", "phone"] {
        assert!((at(name).width - width).abs() <= 1.0, "{name}");
    }
    let alerts = [
        "email-alerts",
        "alert-email",
        "telegram-alerts",
        "telegram-chat-id",
    ];
    let alerts = alerts.map(at);
    assert!(alerts.iter().all(|place| place.top > second.top));
    let middles = alerts.map(|place| place.centre().1);
    assert!(
        middles.iter().all(|y| (y - middles[0]).abs() < 1.0),
        "{middles:?}"
    );
    assert!(alerts.windows(2).all(|pair| pair[0].left < pair[1].left));
    assert_labels(card(&state));
    app.resize(760.0, 820.0);
    let state = app.state();
    let at = |name: &str| place(&state, &format!("player-1-{name}"));
    assert!((at("first-name").top - at("last-name").top).abs() < 1.0);
    assert!(at("username").top > at("first-name").top, "two by two");
    app.close();
}

#[test]
fn test_copy_button_is_inside_each_detail_field() {
    let app = Found::Two.open();
    for name in ROWS.concat() {
        let (copy, field) = (format!("player-1-{name}-copy"), format!("player-1-{name}"));
        app.hover(&copy);
        let state = app.wait_for("what it copies", |state| {
            state.hints().first().is_some_and(|hint| {
                let what = hint.strip_prefix("Copy ");
                what.is_some_and(|what| !what.is_empty())
            })
        });
        let (copy, field) = (place(&state, &copy), place(&state, &field));
        assert!(copy.left > field.left, "{name}");
        assert!((copy.centre().1 - field.centre().1).abs() < 1.0, "{name}");
        if name != "country" {
            let end = field.left + field.width;
            assert!((copy.left + copy.width - end).abs() <= 1.0, "{name}");
        }
    }
    app.close();
}

#[test]
fn test_birth_date_is_typed_with_its_format_as_the_hint() {
    let app = Found::Two.open();
    let state = app.state();
    let field = &state.page()["cards"][1]["fields"]["birth_date"];
    let said = [&field["label"], &field["hint"]];
    assert_eq!(said, ["Date of birth", "YYYY-MM-DD"]);
    let mut names = state.names();
    names.retain(|name| name.starts_with("player-2-birth-date"));
    names.sort_unstable();
    let expected = ["player-2-birth-date", "player-2-birth-date-copy"];
    assert_eq!(names, expected, "the copy button is all there is in it");
    app.close();
}
