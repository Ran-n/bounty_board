/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:32.917115
+ Revised: 	2026/12/23 15:00:30.481086
*/

//! The registered filter: the ported cases of `tests/ui/test_store_entry.py` about it.

use super::{
    made_up::{ANA, RAN, Stored, World},
    support::Shown,
};
use bounty_board_entries::testing::GetHook;
use bounty_board_settings::{SecretVaultError, SettingsRepository};
use bounty_board_stores::{
    StoreEvent,
    testing::{in_madrid, store_event},
};
use gpui::TestAppContext;
use jiff::civil::date;
use serde_json::{Value, json};
use std::sync::Arc;

/// Python's `listed`: event 1 at Dragon Cards and 2 at Hobby Port upcoming, 3 cancelled, 4 already over; the players
/// ran and ana, `signed_in` of them signed in to TCG+.
fn listed(signed_in: &[i64]) -> World {
    let world = World::signed_in(signed_in).at_home();
    let hobby = StoreEvent {
        store_id: 30,
        store_name: "Hobby Port".to_owned(),
        ..store_event(2)
    };
    let gone = StoreEvent {
        store_name: "Gone Cards".to_owned(),
        cancelled: true,
        ..store_event(3)
    };
    let over = StoreEvent {
        starts_at: in_madrid(date(2026, 10, 3).at(17, 0, 0, 0)),
        ..store_event(4)
    };
    let events = [store_event(1), hobby, gone, over];
    world.found(events.into_iter().map(Stored::new).collect());
    world
}

/// Python's `entered`: both signed in, ran entered in event 1, ana in event 2.
fn entered() -> World {
    let world = listed(&[RAN, ANA]);
    world.cards.enter(RAN, &[1]);
    world.cards.enter(ANA, &[2]);
    world
}

fn registered(shown: &mut Shown<'_>) -> Value {
    shown.told()["filters"]["registered"].take()
}

fn pick(shown: &mut Shown<'_>, value: &str) {
    let value = value.to_owned();
    shown.change(move |tab, cx| tab.change(|list| list.registered.pick(&value), cx));
}

fn filtered<'a>(world: &World, value: &str, cx: &'a mut TestAppContext) -> Shown<'a> {
    let mut shown = Shown::new(world, cx);
    pick(&mut shown, value);
    shown
}

fn type_count(shown: &mut Shown<'_>) -> i64 {
    let rows = shown.told()["filters"]["types"]["rows"].take();
    let rows = rows.as_array().expect("rows").iter().skip(1);
    rows.map(|row| row[1].as_i64().expect("a count")).sum()
}

#[gpui::test]
fn test_registered_filter_lists_signed_in_players_only(cx: &mut TestAppContext) {
    let world = listed(&[ANA]);
    let mut shown = Shown::new(&world, cx);
    let filter = registered(&mut shown);
    assert_eq!(
        filter["options"],
        json!(["All events", "Anyone registered", "ana"])
    );
    assert_eq!(
        filter["tip"],
        "Only events these players are registered for on TCG+"
    );
}

#[gpui::test]
fn test_registered_filter_is_greyed_out_with_nobody_signed_in(cx: &mut TestAppContext) {
    let world = listed(&[]);
    let mut shown = Shown::new(&world, cx);
    let filter = registered(&mut shown);
    assert_eq!(
        (&filter["enabled"], &filter["value"]),
        (&false.into(), &"".into())
    );
    assert_eq!(
        filter["tip"],
        "Sign a player in to TCG+ on the Players tab to filter by entries"
    );
}

#[gpui::test]
fn test_registered_filter_keeps_one_players_events(cx: &mut TestAppContext) {
    let world = entered();
    assert_eq!(filtered(&world, &RAN.to_string(), cx).listed(), [1]);
}

#[gpui::test]
fn test_registered_filter_anyone(cx: &mut TestAppContext) {
    let world = entered();
    let mut shown = filtered(&world, "*", cx);
    let listed = shown.listed();
    assert!(listed == [1, 2] && !listed.contains(&3));
}

#[gpui::test]
fn test_registered_filter_counts_unknown_as_not_registered(cx: &mut TestAppContext) {
    let world = listed(&[RAN, ANA]); // TCG+ not asked yet: nobody's entries are known
    assert!(filtered(&world, "*", cx).listed().is_empty());
}

#[gpui::test]
fn test_registered_filter_combines_with_search_and_types(cx: &mut TestAppContext) {
    let world = entered();
    let mut shown = filtered(&world, "*", cx);
    assert_eq!(type_count(&mut shown), 2); // the type menu counts what the filter leaves
    shown.search("hobby");
    assert_eq!(shown.listed(), [2]);
    pick(&mut shown, &RAN.to_string());
    assert!(shown.listed().is_empty());
    assert_eq!(type_count(&mut shown), 0);
}

#[gpui::test]
fn test_registered_filter_is_remembered_and_falls_back_when_signed_out(cx: &mut TestAppContext) {
    let world = entered();
    let ran = RAN.to_string();
    drop(filtered(&world, &ran, cx));
    assert_eq!(world.settings.current().view.stores.registered, ran);
    let mut again = Shown::new(&world, cx); // a restart keeps it
    assert_eq!(registered(&mut again)["value"], *ran);
    world.cards.entries.sign_out(RAN).expect("signed out");
    let mut out = Shown::new(&world, cx);
    assert_eq!(registered(&mut out)["value"], "");
    assert_eq!(world.settings.current().view.stores.registered, "");
}

/// A credential store locked for a moment read as everyone signed out, and the saved filter was lost.
#[gpui::test]
fn regression_registered_filter_is_kept_while_the_vault_cant_be_read(cx: &mut TestAppContext) {
    let world = entered();
    let ran = RAN.to_string();
    drop(filtered(&world, &ran, cx));
    let locked: GetHook = Arc::new(|_, _| Some(Err(SecretVaultError("locked".to_owned()))));
    world.cards.vault.hook(Some(locked));
    let mut shown = Shown::new(&world, cx);
    assert_eq!(registered(&mut shown)["value"], *ran);
    assert_eq!(world.settings.current().view.stores.registered, ran);
}

#[gpui::test]
fn test_registered_filter_empty_state_text(cx: &mut TestAppContext) {
    let world = listed(&[RAN, ANA]);
    let mut shown = filtered(&world, "*", cx);
    assert_eq!(
        shown.told()["nothing"],
        "No events with these players registered."
    );
    shown.search("nowhere at all");
    assert_ne!(
        shown.told()["nothing"],
        "No events with these players registered."
    );
}

#[gpui::test]
fn test_store_page_ignores_the_registered_filter(cx: &mut TestAppContext) {
    let world = entered();
    let mut shown = filtered(&world, &ANA.to_string(), cx);
    assert_eq!(shown.listed(), [2]);
    shown.open_store(Some(7));
    let told = shown.told();
    assert_eq!(told["store"]["name"], "Dragon Cards");
    let rows = json!([
        "store",
        "SATURDAY 10 OCTOBER",
        "card 1",
        "card 3",
        "PAST EVENTS",
        "card 4"
    ]);
    assert_eq!(told["rows"], rows); // ran's and the cancelled one too
}
