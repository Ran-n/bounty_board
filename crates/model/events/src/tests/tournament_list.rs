/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:39:36.345461
+ Revised: 	2026/12/23 15:00:18.189682
*/

//! What the Tournaments tab lists by: the distances, the region chips and a calendar export.

use crate::tournament_list::{
    CalendarExport, DISTANCES, RegionChoice, distance_in_force, offered_distance,
};
use bounty_board_core::option_filter::Toggle;
use std::collections::BTreeSet;

fn regions(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

fn set(names: &[&str]) -> BTreeSet<String> {
    regions(names).into_iter().collect()
}

#[test]
fn unit_a_saved_distance_is_shown_only_when_it_is_offered() {
    assert_eq!(DISTANCES, [0, 100, 250, 500, 1000, 2000]);
    assert_eq!(offered_distance(500), 500);
    assert_eq!(offered_distance(300), 0);
    assert_eq!(offered_distance(-1), 0);
}

#[test]
fn unit_no_distance_limit_applies_without_a_home() {
    assert_eq!(distance_in_force(500, Some("Vigo")), 500);
    assert_eq!(distance_in_force::<&str>(500, None), 0);
    assert_eq!(distance_in_force(0, Some(())), 0);
}

#[test]
fn unit_with_nothing_saved_the_followed_regions_are_picked() {
    let mut choice = RegionChoice::new(None);
    assert_eq!(choice.saved(), None);
    assert!(choice.picked().is_empty());
    choice.offer(regions(&["Europe", "Oceania"]), |region| region == "Europe");
    assert_eq!(choice.offered(), ["Europe", "Oceania"]);
    assert_eq!(choice.picked(), set(&["Europe"]));
    assert_eq!(choice.saved(), Some(regions(&["Europe"])));
    assert!(choice.is_on(Toggle::Option("Europe")) && !choice.is_on(Toggle::Option("Oceania")));
    assert!(!choice.is_on(Toggle::All));
}

#[test]
fn regression_nothing_on_offer_yet_saves_no_choice() {
    // A fresh install drew the tab before its first check: no region stayed picked, and the tab empty.
    let mut choice = RegionChoice::new(None);
    choice.offer(Vec::new(), |_| true);
    assert_eq!(choice.saved(), None);
    choice.offer(regions(&["Europe", "Oceania"]), |region| region == "Europe");
    assert_eq!(choice.picked(), set(&["Europe"]));
}

#[test]
fn unit_a_saved_choice_wins_over_the_followed_regions_and_is_kept_when_read_again() {
    let saved = regions(&["Oceania", "Gone"]);
    let mut choice = RegionChoice::new(Some(&saved));
    choice.offer(regions(&["Europe", "Oceania"]), |_| true);
    assert_eq!(choice.picked(), set(&["Gone", "Oceania"]));
    choice.offer(regions(&["Europe", "Oceania", "Asia"]), |_| true);
    assert_eq!(
        choice.saved(),
        Some(regions(&["Gone", "Oceania"])),
        "sorted"
    );
}

#[test]
fn unit_all_picks_every_region_then_none() {
    let mut choice = RegionChoice::new(None);
    choice.offer(regions(&["Europe", "Oceania"]), |region| region == "Europe");
    choice.toggle(Toggle::All);
    assert_eq!(choice.picked(), set(&["Europe", "Oceania"]));
    assert!(choice.is_on(Toggle::All));
    choice.toggle(Toggle::All);
    assert!(choice.picked().is_empty() && !choice.is_on(Toggle::All));
    assert_eq!(
        choice.saved(),
        Some(Vec::new()),
        "none picked is remembered too"
    );
}

#[test]
fn unit_a_region_flips_and_picking_every_one_lights_all() {
    let mut choice = RegionChoice::new(None);
    choice.offer(regions(&["Europe", "Oceania"]), |region| region == "Europe");
    choice.toggle(Toggle::Option("Oceania"));
    assert!(choice.is_on(Toggle::All));
    assert_eq!(
        choice.saved(),
        Some(regions(&["Europe", "Oceania"])),
        "a list, never `None`"
    );
    choice.toggle(Toggle::Option("Europe"));
    assert_eq!(choice.picked(), set(&["Oceania"]));
}

#[test]
fn unit_a_region_clicked_before_any_is_on_offer_is_picked_alone() {
    let mut choice = RegionChoice::new(None);
    choice.toggle(Toggle::Option("Europe"));
    assert_eq!(choice.picked(), set(&["Europe"]));
    choice.offer(regions(&["Europe"]), |_| false);
    assert!(choice.is_on(Toggle::All), "kept once the regions are known");
}

#[test]
fn regression_all_clicked_before_the_regions_are_known_keeps_the_followed_default() {
    let mut choice = RegionChoice::new(None);
    choice.toggle(Toggle::All);
    assert_eq!(
        choice.saved(),
        None,
        "nothing to save over the followed regions"
    );
    choice.offer(regions(&["Europe", "Oceania"]), |region| region == "Europe");
    assert_eq!(choice.picked(), set(&["Europe"]));
}

#[test]
fn unit_a_calendar_export_keeps_the_dated_ones_and_names_the_file_for_one_or_many() {
    let one = CalendarExport::of(vec![Some(1)], Option::is_some);
    assert_eq!(
        (one.file_name, one.dated.as_slice()),
        ("tournament.ics", &[Some(1)][..])
    );
    let many = CalendarExport::of(vec![Some(1), None, Some(3)], Option::is_some);
    assert_eq!(many.file_name, "tournaments.ics");
    assert_eq!(many.dated, [Some(1), Some(3)]);
    assert!(!many.is_empty());
    let undated = CalendarExport::of(vec![None::<i32>], Option::is_some);
    assert!(undated.is_empty() && undated.file_name == "tournament.ics");
    let nothing = CalendarExport::of(Vec::<i32>::new(), |_| true);
    assert!(nothing.is_empty() && nothing.file_name == "tournaments.ics");
}
