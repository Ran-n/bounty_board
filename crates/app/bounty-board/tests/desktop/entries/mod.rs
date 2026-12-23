/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 08:33:29.628338
+ Revised: 	2026/12/21 10:54:37.297255
*/

//! Automatic entries across the window, in a world whose clock runs (`Twist::AutoEntry`): Dragon Cards' event opens for
//! entries `ENTRIES_OPEN_AFTER` into each run. Armed by hand or by a rule made from its Details, the event is entered
//! by the app at the opening, the chip says so and the AUTO-ENTRY alert goes out. The ported cases of
//! `tests/desktop/test_auto_entry.py` and `test_auto_entry_rules.py`.

use crate::app;
use bounty_board::demo::{ENTRIES_OPEN_AFTER, TWISTS_ENV, outside::asked};
use bounty_board_ui_shared::harness::{App, State};
use serde_json::Value;
use std::time::{Duration, Instant};

const WORLD: &str = "auto-entry";
/// Ana's chip on Dragon Cards' event.
const CHIP: &str = "entry-101-1";

fn started() -> App {
    App::drawn(app().environment(TWISTS_ENV, WORLD))
}

fn again(app: App) -> App {
    let home = app.close_and_keep();
    let app = App::start_in(home, self::app().environment(TWISTS_ENV, WORLD));
    app.wait_for("the window", |state| state.frame() > 0);
    app
}

/// The Stores tab, Dragon Cards' event read.
fn on_stores(app: &App) {
    app.click("tab-stores");
    app.wait_for("the chip", |state| look(state).is_some());
}

/// What `CHIP` says it is: arm, armed, entered…
fn look(state: &State) -> Option<String> {
    fn find(value: &Value) -> Option<String> {
        match value {
            Value::Object(map) if map.get("name").and_then(Value::as_str) == Some(CHIP) => {
                map.get("look").and_then(Value::as_str).map(str::to_owned)
            }
            Value::Object(map) => map.values().find_map(find),
            Value::Array(items) => items.iter().find_map(find),
            _ => None,
        }
    }
    find(&state.page()["shown"])
}

/// The rules of automatic entries on Ana's card, as the Players tab shows them.
fn rules_of_ana(state: &State) -> Vec<Value> {
    let cards = state.page()["shown"]["cards"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let ana = cards.into_iter().find(|card| card["id"] == 1);
    ana.and_then(|card| card["rules"].as_array().cloned())
        .unwrap_or_default()
}

/// Wait up to `limit` for `text` in the log.
fn logs_within(app: &App, text: &str, limit: Duration) {
    let deadline = Instant::now() + limit;
    while !app.log().contains(text) {
        assert!(
            Instant::now() < deadline,
            "the log never said {text:?}:\n{}",
            app.log()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The entry made at the opening, fast, the chip turned to entered and the AUTO-ENTRY alert sent.
fn entered_at_the_opening(app: &App) {
    let limit = ENTRIES_OPEN_AFTER + Duration::from_secs(30);
    logs_within(
        app,
        "automatic entry: player 1, TCG+ event 101, try 1: registered",
        limit,
    );
    let log = app.log();
    let line = log
        .lines()
        .find(|line| line.contains("TCG+ event 101, try 1: registered"))
        .unwrap_or_default();
    let ms: u64 = line
        .rsplit('(')
        .next()
        .and_then(|tail| tail.split(' ').next())
        .and_then(|ms| ms.parse().ok())
        .expect(line);
    assert!(ms < 1000, "{line}");
    app.wait_for("the chip entered", |state| {
        look(state).as_deref() == Some("entered")
    });
    app.wait_for("the AUTO-ENTRY alert", |_| {
        asked(app.home())
            .iter()
            .any(|(port, what)| port == "sent" && what.to_string().contains("AUTO-ENTRY"))
    });
    assert_eq!(app.errors(), "");
}

#[test]
fn test_arm_then_entered_at_the_opening() {
    let app = started();
    on_stores(&app);
    assert_eq!(look(&app.state()).as_deref(), Some("arm"));
    app.click(CHIP);
    app.wait_for_log("player 1 armed for TCG+ event 101");
    app.wait_for("the chip armed", |state| {
        look(state).as_deref() == Some("armed")
    });
    let app = again(app); // the arm is in the database: it comes back
    on_stores(&app);
    assert_eq!(
        look(&app.state()).as_deref(),
        Some("armed"),
        "the arm was lost"
    );
    entered_at_the_opening(&app);
    app.close();
}

#[test]
fn test_the_weekly_shortcut_adds_a_rule_that_arms_the_event() {
    let app = started();
    on_stores(&app);
    app.click("details-101");
    app.wait_for("the details read", |state| {
        state.visible("details-101-panel").is_some()
    });
    // "Enter Ana here every Saturday"
    app.wait_for("the weekly shortcut", |state| {
        state.visible("habit-101-1").is_some()
    });
    app.click("habit-101-1");
    app.wait_for_log("armed for TCG+ event 101 by a rule");
    app.wait_for("the chip armed", |state| {
        look(state).as_deref() == Some("armed")
    });
    let app = again(app);
    app.click("tab-players");
    // the tab is told before its players are read: wait for them
    let state = app.wait_for("the rule on Ana's card", |state| {
        state.page()["tab"] == "players"
            && rules_of_ana(state)
                .iter()
                .any(|rule| rule["place"] == "store:7")
    });
    let rules = rules_of_ana(&state);
    let made: Vec<_> = rules
        .iter()
        .filter(|rule| rule["place"] == "store:7")
        .collect();
    assert_eq!(made.len(), 1, "one rule for Dragon Cards: {rules:?}");
    let days = &made[0]["days"];
    let ticked = |day: &str| {
        days.as_array()
            .is_some_and(|days| days.iter().any(|on| on == day))
    };
    assert!(ticked("Sat") && !ticked("Mon"), "the rule's days: {days}");
    assert_eq!(app.errors(), "");
    app.close();
}
