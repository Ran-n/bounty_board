/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:09.576008
+ Revised: 	2026/12/20 15:58:09.576008
*/

//! What the Settings tab offers, and what a pick does to the settings.

use crate::{
    ALL_REGIONS, AlertSettings, AlertSwitch, BrowserChoice, FolderOpener, HomeLocation,
    InstalledBrowser,
    choices::{
        diagnostics_name, follows_every_region, home_text, language_choice, toggle_choice,
        toggle_region,
    },
    testing::FakeFolders,
};
use bounty_board_i18n::{LANGUAGES, SYSTEM, Translator};
use std::{collections::HashSet, path::Path, sync::atomic::Ordering};

fn list(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// `regions` after clicks on the chips of `clicked`.
fn followed(regions: &[&str], clicked: &[&str]) -> Vec<String> {
    let mut regions = list(regions);
    for region in clicked {
        toggle_region(&mut regions, region);
    }
    regions
}

#[test]
fn unit_a_region_is_added_last_and_taken_away_again() {
    let both = followed(&["Europe"], &["Oceania"]);
    assert_eq!(both, list(&["Europe", "Oceania"]));
    let one = followed(&["Europe"], &["Oceania", "Europe"]);
    assert_eq!(one, list(&["Oceania"]));
}

#[test]
fn unit_there_is_always_a_region_followed() {
    assert_eq!(followed(&["Oceania"], &["Oceania"]), list(&["Europe"]));
    assert_eq!(followed(&["Europe"], &["Europe"]), list(&["Europe"]));
    let every = followed(&["Oceania"], &[ALL_REGIONS]);
    assert_eq!(every, list(&[ALL_REGIONS]));
    assert!(follows_every_region(&every));
    let back = followed(&["Oceania"], &[ALL_REGIONS, ALL_REGIONS]);
    assert_eq!(back, list(&["Europe"]));
    assert!(!follows_every_region(&back));
}

#[test]
fn unit_a_type_is_chosen_after_the_others_and_all_may_go() {
    let mut chosen = list(&["Regional"]);
    toggle_choice(&mut chosen, "Treasure Cup");
    assert_eq!(chosen, list(&["Regional", "Treasure Cup"]));
    toggle_choice(&mut chosen, "Regional");
    toggle_choice(&mut chosen, "Treasure Cup");
    assert_eq!(chosen, list(&[]));
}

#[test]
fn unit_each_switch_turns_its_own_setting_and_is_named_in_the_catalog() {
    let translator = Translator::bundled();
    let mut names = HashSet::new();
    for switch in AlertSwitch::ALL {
        let mut alerts = AlertSettings::default();
        let before = switch.is_on(&alerts);
        *switch.setting(&mut alerts) = !before;
        let turned = AlertSwitch::ALL
            .into_iter()
            .filter(|one| one.is_on(&alerts) != one.is_on(&AlertSettings::default()));
        assert_eq!(turned.collect::<Vec<_>>(), [switch]);
        let saved = serde_json::to_value(&alerts).expect("the settings are JSON");
        assert_eq!(saved[switch.name()], !before, "{switch:?}");
        let key = format!("settings.alerts.{}", switch.name());
        assert_ne!(translator.t(&key, &[]), key);
        assert!(names.insert(switch.name()));
    }
}

#[test]
fn unit_a_language_the_app_does_not_speak_follows_the_system() {
    for (code, _) in LANGUAGES {
        assert_eq!(language_choice(code), code);
    }
    for saved in ["", "xx", "EN"] {
        assert_eq!(language_choice(saved), SYSTEM, "{saved}");
    }
}

#[test]
fn unit_a_browser_that_is_gone_is_missing_until_it_is_back() {
    let firefox = InstalledBrowser {
        key: "FIREFOX.EXE".to_owned(),
        name: "Firefox".to_owned(),
        executable: "C:/ff/firefox.exe".into(),
    };
    let installed = [firefox];
    let of = |saved| BrowserChoice::of(saved, &installed);
    assert_eq!(of(""), BrowserChoice::Default);
    assert_eq!(of("FIREFOX.EXE"), BrowserChoice::Picked("FIREFOX.EXE"));
    assert_eq!(of("Opera"), BrowserChoice::Missing);
}

#[test]
fn unit_the_home_is_said_with_its_coordinates_in_the_languages_own_decimals() {
    let translator = Translator::bundled();
    let mut home = HomeLocation::default();
    assert_eq!(home_text(&home, &translator), "Not set");
    home = HomeLocation {
        label: "Vigo, Spain".to_owned(),
        latitude: Some(42.24),
        longitude: Some(-8.72),
    };
    assert_eq!(
        home_text(&home, &translator),
        "Vigo, Spain (42.2400; -8.7200)"
    );
    translator.choose("es");
    assert_eq!(
        home_text(&home, &translator),
        "Vigo, Spain (42,2400; -8,7200)"
    );
}

#[test]
fn unit_the_diagnostics_are_named_after_the_minute_they_were_saved() {
    let now = jiff::civil::date(2026, 10, 4).at(9, 5, 59, 0);
    let name = "bounty_board-diagnostics-2026-10-04_0905.zip";
    assert_eq!(diagnostics_name(now), name);
}

#[test]
fn unit_the_fake_file_manager_keeps_what_it_was_asked_for() {
    let folders = FakeFolders::default();
    folders.open(Path::new("C:/data")).expect("opens");
    folders.fail.store(true, Ordering::Relaxed);
    let refused = folders.open(Path::new("C:/logs"));
    assert_eq!(refused.expect_err("refused").to_string(), "no explorer");
    assert_eq!(folders.opened(), [Path::new("C:/data")]);
}
