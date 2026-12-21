/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:30:50.030054
+ Revised: 	2026/12/21 00:28:46.024136
*/

//! The Players tab in the whole window, on the demo world and its real database: the two players, one signed in to
//! TCG+; a player added, named, kept and deleted; a name typed when the window closes; and a check that leaves the tab
//! as it is.

use super::{again, assert_every_look, on_tab};
use bounty_board::{composition::Uow, paths::DataFolder};
use bounty_board_core::testing::{FakeClock, start};
use bounty_board_players::SavedPlayers;
use bounty_board_ui_shared::harness::{App, Key, State};
use serde_json::Value;
use std::sync::Arc;

/// The tab with the players read.
fn read() -> App {
    let app = on_tab("players");
    app.wait_for("the players", |state| tab(state)["loaded"] == true);
    app
}

fn tab(state: &State) -> &Value {
    &state.page()["shown"]
}

/// The cards' titles, in their order.
fn titles(state: &State) -> Vec<String> {
    let cards = tab(state)["cards"].as_array().cloned().unwrap_or_default();
    let titles = cards
        .iter()
        .map(|card| card["title"].as_str().unwrap_or_default().to_owned());
    titles.collect()
}

/// Type `text` over what the field `name` of player `id` holds, the field still in use.
fn type_over(app: &App, (id, name): (i64, &str), text: &str) {
    let field = format!("player-{id}-{}", name.replace('_', "-"));
    super::into_sight(app, ("players", &field));
    app.click(&field);
    app.wait_for("the keyboard in the field", |state| {
        let cards = tab(state)["cards"].as_array().cloned().unwrap_or_default();
        let card = cards.iter().find(|card| card["id"] == id);
        card.is_some_and(|card| card["fields"][name]["focused"] == true)
    });
    app.shortcut("ctrl-a");
    app.type_text(text);
}

#[test]
fn rendered_the_players_tab_shows_both_players_and_who_is_signed_in() {
    let app = read();
    let state = app.state();
    assert_eq!(titles(&state), ["Ana Outeiro", "Bruno Costa"]);
    let cards = &tab(&state)["cards"];
    assert_eq!(cards[0]["account"]["state"], "signed-in");
    assert_eq!(cards[1]["account"]["state"], "signed-out");
    assert_eq!(cards[0]["fields"]["email"]["text"], "ana@example.test");
    assert_eq!(
        cards[0]["rules"].as_array().map(Vec::len),
        Some(1),
        "her rule"
    );
    assert_eq!(cards[1]["rules"], serde_json::json!([]));
    assert_every_look(&app, "players/cards");
    app.close();
}

/// A player added and named is kept in the app's database: there after a restart, and gone once deleted.
#[test]
fn test_a_player_added_named_and_deleted_is_kept_in_the_database() {
    let app = read();
    app.click("players-add");
    app.wait_for("a third card", |state| titles(state).len() == 3);
    type_over(&app, (3, "first_name"), "Carla");
    app.press(Key::Enter);
    app.wait_for("the name saved", |state| titles(state)[2] == "Carla");
    let app = again(app);
    app.click("tab-players");
    let state = app.wait_for("the players", |state| titles(state).len() == 3);
    assert_eq!(titles(&state), ["Ana Outeiro", "Bruno Costa", "Carla"]);
    super::into_sight(&app, ("players", "player-3-more"));
    app.click("player-3-more");
    app.click("player-3-more-delete");
    app.wait_for("the question", |state| {
        state.visible("player-3-delete").is_some()
    });
    app.click("player-3-delete");
    app.wait_for("two cards", |state| titles(state).len() == 2);
    let app = again(app);
    app.click("tab-players");
    let state = app.wait_for("the players", |state| tab(state)["loaded"] == true);
    assert_eq!(titles(&state), ["Ana Outeiro", "Bruno Costa"]);
    app.close();
}

/// A name typed and the window closed before it was left: its save to the database is started as the window closes
/// and waited for, so the next start shows it.
#[test]
fn test_a_name_typed_then_the_window_closed_is_kept() {
    let app = read();
    type_over(&app, (2, "last_name"), "Costa Lima");
    let app = again(app);
    app.click("tab-players");
    let state = app.wait_for("the players", |state| tab(state)["loaded"] == true);
    assert_eq!(titles(&state), ["Ana Outeiro", "Bruno Costa Lima"]);
    app.close();
}

/// A check that ends while the Players tab is open doesn't read the tab again: a player added behind it, as another
/// copy of the database would, shows only once the tab is opened again.
#[test]
fn test_background_refresh_leaves_the_players_tab_alone() {
    let app = read();
    add_a_player_behind_the_tab(&app);
    let checks = checks_of_the_site(&app);
    app.click("check-now");
    app.wait_for("the check's end", |state| {
        checks_of_the_site(&app) > checks && state.page()["header"]["at_work"] == false
    });
    assert_eq!(
        titles(&app.state()),
        ["Ana Outeiro", "Bruno Costa"],
        "not read again"
    );
    app.click("tab-events");
    app.wait_for("the other tab", |state| state.page()["tab"] == "events");
    app.click("tab-players");
    app.wait_for("the player added, once the tab is opened again", |state| {
        titles(state).len() == 3
    });
    app.close();
}

/// A player added to the app's database from outside the window.
fn add_a_player_behind_the_tab(app: &App) {
    let folder = DataFolder::at(app.home().to_owned()).expect("the app's data folder");
    let database = Uow::open(folder.database()).expect("the app's database, opened beside it");
    let players = SavedPlayers::new(database, Arc::new(FakeClock::new(start())));
    players.add().expect("a third player");
}

/// How often the made-up site was asked for its events: once a check.
fn checks_of_the_site(app: &App) -> usize {
    let asked = bounty_board::demo::outside::asked(app.home()).into_iter();
    asked
        .filter(|(port, what)| port == "site" && what == "the events list")
        .count()
}
