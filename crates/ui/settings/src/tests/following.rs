/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:49.718613
+ Revised: 	2026/12/20 15:58:49.718613
*/

//! What is followed and what alerts: chips, switches and numbers (`test_settings_sections.py`, `test_views.py`,
//! `test_stores.py`, `test_types_players_prizes.py`).

use super::{
    made_up::World,
    shown::{Shown, act, show},
};
use crate::{layout::slug, sections::alerts::Types};
use bounty_board_settings::{ALL_REGIONS, AlertSwitch};
use gpui::TestAppContext;

fn toggle(shown: &mut Shown, region: &str) -> Vec<String> {
    act!(shown, following, |section, cx| section.toggle(region, cx));
    shown.world.current().regions.clone()
}

#[gpui::test]
fn test_following_a_region_adds_it_and_unfollowing_removes_it(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    assert_eq!(toggle(&mut shown, "Oceania"), ["Europe", "Oceania"]);
    assert_eq!(toggle(&mut shown, "Europe"), ["Oceania"]);
}

#[gpui::test]
fn test_settings_region_chips(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    assert_eq!(slug("North America"), "north-america"); // what its chip is found by
    assert_eq!(toggle(&mut shown, "Oceania"), ["Europe", "Oceania"]);
}

#[gpui::test]
fn test_unfollowing_the_last_region_falls_back_to_europe(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    assert_eq!(toggle(&mut shown, "Europe"), ["Europe"]);
}

/// That the others are dimmed meanwhile is in `rendered_following_every_region_dims_the_others`.
#[gpui::test]
fn test_the_all_regions_chip_follows_everything_and_a_second_click_goes_back_to_europe(
    cx: &mut TestAppContext,
) {
    let mut shown = show(World::new(), cx);
    assert_eq!(toggle(&mut shown, ALL_REGIONS), [ALL_REGIONS]);
    assert_eq!(toggle(&mut shown, ALL_REGIONS), ["Europe"]);
}

#[gpui::test]
fn unit_a_region_that_cannot_be_saved_is_told_and_stays(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    shown.world.refuse_saves();
    assert_eq!(toggle(&mut shown, "Oceania"), ["Europe"]);
    assert!(shown.failure().starts_with("Could not save the setting:"));
}

/// A click on the chip of `option` in `types`.
fn pick(shown: &mut Shown, types: Types, option: &str) {
    act!(shown, alerts, |section, cx| section
        .toggle_type(types, option, cx));
}

#[gpui::test]
fn test_settings_tournament_type_chips_choose_what_alerts(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    pick(&mut shown, Types::Tournaments, "Treasure Cup");
    let chosen = shown.world.current().alerts.tournament_types.clone();
    assert_eq!(chosen, ["Regional", "Treasure Cup"]);
    pick(&mut shown, Types::Tournaments, "Regional");
    let chosen = shown.world.current().alerts.tournament_types.clone();
    assert_eq!(chosen, ["Treasure Cup"]);
}

#[gpui::test]
fn test_settings_store_event_type_chips_toggle_alerts(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    let party = "Pirates Party".to_owned();
    assert!(shown.world.current().stores.alert_kinds.contains(&party));
    pick(&mut shown, Types::StoreEvents, &party);
    assert!(!shown.world.current().stores.alert_kinds.contains(&party));
    pick(&mut shown, Types::StoreEvents, &party);
    let settings = shown.world.current();
    assert_eq!(settings.stores.alert_kinds.last(), Some(&party));
}

#[gpui::test]
fn test_settings_entered_only_reminders_switch_saves(cx: &mut TestAppContext) {
    let shown = show(World::new(), cx);
    let which = AlertSwitch::RemindersEnteredOnly;
    let label = bounty_board_i18n::t(&format!("settings.alerts.{}", which.name()));
    assert_eq!(label, "Remind only for events I'm going to or entered in");
    assert!(!shown.world.current().alerts.reminders_entered_only);
    act!(shown, alerts, |section, cx| section
        .switch(which, &true, cx));
    assert!(shown.world.current().alerts.reminders_entered_only);
}

#[gpui::test]
fn unit_a_switch_that_cannot_be_saved_is_told_and_stays(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    shown.world.refuse_saves();
    act!(shown, alerts, |section, cx| section.switch(
        AlertSwitch::Reminders,
        &false,
        cx
    ));
    assert!(shown.failure().starts_with("Could not save the setting:"));
    assert!(shown.world.current().alerts.reminders);
}
