/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:36.091949
+ Revised: 	2026/12/20 15:43:36.484137
*/

//! "Enter automatically" on a player's card: rules added, changed in place and deleted.

use super::{
    desk::{BUG, Desk, bad},
    guarded::Trouble,
};
use crate::rules::{with_day, with_kind, with_place};
use bounty_board_entries::{AutoEntryRule, RuleScope};
use bounty_board_players::RulePlace;
use gpui::TestAppContext;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// One player, "ran", and the first rule added to their card.
fn added(cx: &mut TestAppContext) -> (Desk<'_>, i64) {
    let (mut desk, ran) = Desk::with_one(&[("username", "ran")], cx);
    desk.done(|tab, cx| tab.add_rule(ran, cx));
    (desk, ran)
}

/// The one rule as the card shows it.
fn line(desk: &mut Desk<'_>, player: i64) -> Value {
    let mut rules = desk.card(player)["rules"].take();
    assert_eq!(rules.as_array().map(Vec::len), Some(1));
    rules[0].take()
}

/// The one rule as stored.
fn stored(desk: &Desk<'_>) -> AutoEntryRule {
    let mut rules = desk.world.rules();
    assert_eq!(rules.len(), 1);
    rules.remove(0)
}

/// Store the one rule as `change` makes it.
fn change(desk: &mut Desk<'_>, change: impl FnOnce(&AutoEntryRule) -> AutoEntryRule) {
    let changed = change(&stored(desk));
    desk.done(|tab, cx| tab.save_rule(changed, cx));
}

#[gpui::test]
fn test_add_rule_adds_a_line_that_asks_for_a_day_and_a_type(cx: &mut TestAppContext) {
    let (mut desk, ran) = added(cx);
    let rule = stored(&desk);
    assert_eq!((rule.player_id, rule.scope), (ran, RuleScope::Favourites));
    let line = line(&mut desk, ran);
    assert_eq!(line["asks"], "Pick at least one day and one type");
    assert_eq!(desk.card(ran)["rules_title"], "Enter automatically");
    let places = json!([
        ["favourites", "Favourite stores"],
        ["radius", "Within 10 km"],
        ["store:7", "Dragon Cards"],
        ["store:30", "Hobby Port"],
    ]);
    assert_eq!(line["places"], places);
    assert_eq!(line["place"], "favourites");
}

#[gpui::test]
fn test_ticking_a_type_and_unticking_a_day_saves_at_once(cx: &mut TestAppContext) {
    let (mut desk, ran) = added(cx);
    change(&mut desk, |rule| with_kind(rule, "Store Tournament"));
    change(&mut desk, |rule| with_day(rule, 0));
    let rule = stored(&desk);
    assert_eq!(rule.kinds, BTreeSet::from(["Store Tournament".to_owned()]));
    assert_eq!(rule.weekdays, (1..7).collect());
    let line = line(&mut desk, ran);
    assert_eq!(line["asks"], Value::Null);
    let rest = json!(["Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]);
    assert_eq!(line["days"], rest);
}

#[gpui::test]
fn test_picking_a_store_makes_it_a_store_rule(cx: &mut TestAppContext) {
    let (mut desk, ran) = added(cx);
    change(&mut desk, |rule| with_place(rule, RulePlace::Store(30)));
    let rule = stored(&desk);
    assert_eq!((rule.scope, rule.store_id), (RuleScope::Store, Some(30)));
    assert_eq!(line(&mut desk, ran)["place"], "store:30");
}

#[gpui::test]
fn test_delete_removes_the_line(cx: &mut TestAppContext) {
    let (mut desk, ran) = added(cx);
    let id = stored(&desk).id.expect("an ID");
    desk.done(|tab, cx| tab.delete_rule(id, cx));
    assert_eq!(desk.world.rules(), []);
    assert_eq!(desk.card(ran)["rules"], json!([]));
}

#[gpui::test]
fn test_rules_are_there_after_a_restart(cx: &mut TestAppContext) {
    let (world, ran) = {
        let (mut desk, ran) = added(cx);
        change(&mut desk, |rule| with_kind(rule, "Pre-release"));
        (desk.world, ran)
    };
    let mut again = Desk::open(world, cx);
    assert_eq!(line(&mut again, ran)["kinds"], json!(["Pre-release"]));
}

#[gpui::test]
fn test_a_failed_save_says_why_and_shows_the_stored_rule(cx: &mut TestAppContext) {
    let (mut desk, ran) = added(cx);
    desk.world.data.fail("save_rule", Some(Trouble::Bug));
    change(&mut desk, |rule| with_kind(rule, "Store Tournament"));
    assert_eq!(desk.told(), [bad(BUG)]);
    let line = line(&mut desk, ran);
    assert_eq!(json!([line["kinds"], line["busy"]]), json!([[], false]));
}

/// A line is dimmed while it is stored. A second change of it then is none: it was made from the line as it was.
#[gpui::test]
fn unit_a_rule_being_stored_is_not_changed_again_until_it_is(cx: &mut TestAppContext) {
    let (mut desk, ran) = added(cx);
    desk.world.data.hold("save_rule");
    let rule = stored(&desk);
    let changes = [with_kind(&rule, "Pre-release"), with_day(&rule, 3)];
    desk.act(|tab, cx| changes.map(|changed| tab.save_rule(changed, cx)));
    assert_eq!(line(&mut desk, ran)["busy"], true);
    desk.world.data.let_go("save_rule");
    desk.rest();
    let line = line(&mut desk, ran);
    let said = json!([line["busy"], line["kinds"]]);
    assert_eq!(said, json!([false, ["Pre-release"]]));
    assert_eq!(line["days"].as_array().map(Vec::len), Some(7));
}
