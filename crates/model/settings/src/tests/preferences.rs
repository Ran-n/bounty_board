/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:05.000394
+ Revised: 	2026/12/20 16:16:04.211229
*/

//! Ported from `tests/domain/test_preferences.py`.

use crate::format::{FormatError, NEWLINE, from_value, to_file_text, to_text, to_value};
use crate::home::{HomeLocation, home_of};
use crate::preferences::Settings;
use crate::python_json::python_json;
use crate::view_state::WindowSize;
use bounty_board_core::geo::Coordinates;
use serde_json::json;

fn round_trip(settings: &Settings) -> Settings {
    from_value(to_value(settings)).unwrap_or_else(|error| panic!("{error}"))
}

fn loaded(value: serde_json::Value) -> Settings {
    from_value(value).unwrap_or_else(|error| panic!("{error}"))
}

fn regions(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

#[test]
fn test_defaults() {
    let s = Settings::default();
    assert!(s.regions == ["Europe"] && s.remind_days_before == 14 && s.theme == "gruvbox");
    assert!(s.alerts.product_releases && s.release_remind_days_before == 1);
    assert_eq!(s.browser, ""); // the Windows default browser
}

#[test]
fn test_round_trip() {
    let mut s = Settings {
        regions: regions(&["Oceania"]),
        event_keywords: regions(&["fest"]),
        ..Settings::default()
    };
    s.email.sender = "me@x.test".to_owned();
    (s.home.latitude, s.home.longitude) = (Some(1.0), Some(2.0));
    assert_eq!(round_trip(&s), s);
}

#[test]
fn test_missing_keys_get_defaults_and_unknown_keys_are_ignored() {
    let s = loaded(json!({"regions": ["*"], "email": {"enabled": true}, "obsolete": 1}));
    assert!(s.regions == ["*"] && s.email.enabled && s.email.smtp_port == 465);
}

#[test]
fn test_nested_value_of_wrong_type_is_rejected() {
    let rejected = from_value(json!({"email": "nope"}));
    assert!(
        matches!(rejected, Err(FormatError::Shape(_))),
        "{rejected:?}"
    );
}

#[test]
fn test_follows_region() {
    let cases = [
        (["Europe"], "Europe", true),
        (["europe"], "Europe", true),
        (["Europe"], "Oceania", false),
        (["*"], "Oceania", true),
    ];
    for (wanted, region, follows) in cases {
        let s = Settings {
            regions: regions(&wanted),
            ..Settings::default()
        };
        assert_eq!(s.follows_region(region), follows, "{wanted:?} {region}");
    }
}

#[test]
fn test_matches_keywords() {
    let cases: [(&[&str], &str, bool); 4] = [
        (&[], "anything", true),
        (&["fest"], "BANDAI Card Games FEST", true),
        (&["treasure"], "Regionals", false),
        (&[" "], "x", true),
    ];
    for (keywords, text, matches) in cases {
        let s = Settings {
            event_keywords: regions(keywords),
            ..Settings::default()
        };
        assert_eq!(s.matches_keywords(text), matches, "{keywords:?} {text}");
    }
}

#[test]
fn test_home_is_set() {
    let mut s = Settings::default();
    assert!(!s.home.is_set());
    (s.home.latitude, s.home.longitude) = (Some(0.0), Some(0.0));
    assert!(s.home.is_set());
    assert_eq!(home_of(&s), Some(Coordinates::new(0.0, 0.0)));
}

#[test]
fn test_home_point_needs_both_coordinates() {
    let mut home = HomeLocation {
        longitude: Some(2.0),
        ..HomeLocation::default()
    };
    assert!(home.point().is_none() && !home.is_set());
    assert_eq!(home_of(&Settings::default()), None);
    home.latitude = Some(1.5);
    assert!(home.point() == Some((1.5, 2.0)) && home.is_set());
}

#[test]
fn test_view_state_defaults() {
    let view = Settings::default().view;
    assert!(
        view.tab == "regionals" && view.regionals.regions.is_none() && view.map.regions.is_none()
    );
    assert!(
        view.window.width == WindowSize::whole(1180)
            && view.window.left.is_none()
            && !view.window.maximized
    );
    assert!(!Settings::default().close_to_tray);
}

#[test]
fn test_view_state_round_trips() {
    let mut s = Settings::default();
    s.view.tab = "map".to_owned();
    s.view.regionals.query = "porto".to_owned();
    s.view.regionals.regions = Some(regions(&["Europe"]));
    s.view.regionals.max_distance_km = 500;
    s.view.events.show_removed = true;
    s.view.map.regions = Some(regions(&["Oceania"]));
    (
        s.view.window.left,
        s.view.window.top,
        s.view.window.maximized,
    ) = (Some(10.0), Some(20.0), true);
    s.close_to_tray = true;
    assert_eq!(round_trip(&s), s);
}

#[test]
fn test_settings_from_before_view_state_still_load() {
    let old = loaded(json!({"regions": ["Europe"], "max_distance_km": 250, "theme": "nord"}));
    assert!(old.theme == "nord" && old.view == Settings::default().view);
}

#[test]
fn test_alerts_follow_region_and_tournament_type() {
    let mut s = Settings {
        regions: regions(&["Europe"]),
        ..Settings::default()
    };
    assert_eq!(s.alerts.tournament_types, ["Regional"]);
    assert!(s.alerts_for("Europe", "Regional"));
    assert!(!s.alerts_for("Europe", "Treasure Cup"));
    assert!(!s.alerts_for("Oceania", "Regional"));
    s.alerts.tournament_types.push("Treasure Cup".to_owned());
    assert!(s.alerts_for("Europe", "Treasure Cup"));
}

#[test]
fn test_product_filters_and_alert_round_trip() {
    let mut s = Settings::default();
    let products = &s.view.products;
    assert!(s.alerts.new_products && products.categories.is_none() && !products.upcoming_only);
    s.alerts.new_products = false;
    s.view.products.query = "op-18".to_owned();
    s.view.products.categories = Some(regions(&["boosters"]));
    s.view.products.upcoming_only = true;
    let back = round_trip(&s);
    assert!(back.view.products == s.view.products && !back.alerts.new_products);
}

#[test]
fn test_settings_from_before_products_still_load() {
    let mut old = to_value(&Settings::default());
    old["view"]
        .as_object_mut()
        .map(|view| view.remove("products"));
    old["alerts"]
        .as_object_mut()
        .map(|alerts| alerts.remove("new_products"));
    let loaded = loaded(old);
    assert!(loaded.view.products.query.is_empty() && loaded.alerts.new_products);
}

#[test]
fn test_debug_log_is_off_by_default_round_trips_and_old_files_load() {
    assert!(!Settings::default().debug_log);
    let on = Settings {
        debug_log: true,
        ..Settings::default()
    };
    assert!(round_trip(&on).debug_log);
    assert!(!loaded(json!({"theme": "gruvbox"})).debug_log);
}

#[test]
fn test_the_stores_tab_radius_overrides_the_listed_one_but_never_narrows_the_search() {
    let mut s = Settings::default();
    // Nothing picked on the tab: the one in settings.
    assert!(s.store_radius_km() == 25 && s.store_search_radius_km() == 25);
    s.view.stores.radius_km = Some(100);
    assert!(s.store_radius_km() == 100 && s.store_search_radius_km() == 100);
    s.view.stores.radius_km = Some(5);
    // Alerts still come from the whole area.
    assert!(s.store_radius_km() == 5 && s.store_search_radius_km() == 25);
    s.view.stores.radius_km = Some(0);
    assert_eq!(s.store_radius_km(), 25);
}

#[test]
fn test_the_stores_tab_radius_survives_a_round_trip_and_old_files_have_none() {
    let mut s = Settings::default();
    s.view.stores.radius_km = Some(150);
    assert_eq!(round_trip(&s).view.stores.radius_km, Some(150));
    assert_eq!(
        loaded(json!({"view": {"stores": {"query": "x"}}}))
            .view
            .stores
            .radius_km,
        None
    );
}

#[test]
fn unit_store_events_alert_by_type_and_by_distance_or_favourite() {
    let mut s = Settings::default();
    s.stores.favourite_stores = vec![7];
    s.stores.alert_kinds = regions(&["Pre-release", "Other"]);
    let stores = &s.stores;
    assert!(stores.alerts_for(1, Some(9.5), "Pre-release"));
    assert!(stores.alerts_for(1, Some(10.0), "Girls Cup")); // a type named from its title follows "Other"
    assert!(!stores.alerts_for(1, Some(10.5), "Pre-release"));
    assert!(!stores.alerts_for(1, None, "Pre-release"));
    assert!(stores.alerts_for(7, None, "Pre-release"));
    assert!(!stores.alerts_for(7, None, "Treasure Cup"));
    s.stores.alert_radius_km = 0; // only favourite stores alert
    assert!(!s.stores.near_enough(1, Some(0.0)) && s.stores.near_enough(7, Some(900.0)));
}

#[test]
fn unit_a_whole_number_written_as_a_float_still_loads_and_a_wrong_type_takes_its_default() {
    let s = loaded(json!({"remind_days_before": 7.0, "view": {"window": {"width": 1400}}}));
    assert!(s.remind_days_before == 7 && s.view.window.width == WindowSize::whole(1400));
    let s = loaded(json!({"remind_days_before": 7.5, "theme": 5, "language": "es"}));
    assert_eq!(
        (s.remind_days_before, s.theme.as_str(), s.language.as_str()),
        (14, "gruvbox", "es")
    );
    assert!(matches!(
        from_value(json!(["not", "an", "object"])),
        Err(FormatError::Shape(_))
    ));
}

#[test]
fn unit_a_window_size_is_written_the_way_it_came() {
    let text = |s: &Settings| python_json(&s.view.window);
    let mut s = Settings::default();
    assert!(text(&s).contains("\"width\": 1180,"), "{}", text(&s));
    s.view.window.width = 1400.0.into();
    assert!(text(&s).contains("\"width\": 1400.0,"), "{}", text(&s));
    s.view.window.height = 900.5.into();
    assert!(text(&s).contains("\"height\": 900.5,"), "{}", text(&s));
    assert_eq!(s.view.window.height.pixels(), 900.5);
    // Equal however written, as Python's `1400 == 1400.0`.
    assert_eq!(WindowSize::whole(1400), WindowSize::from(1400.0));
    assert!(from_value(json!({"view": {"window": {"width": u64::MAX}}})).is_ok());
    let off_screen = loaded(json!({"view": {"window": {"width": -5}}}))
        .view
        .window
        .width;
    assert!(off_screen == WindowSize::whole(-5) && python_json(&off_screen) == "-5");
    let huge = loaded(json!({"view": {"window": {"width": 1e300}}}))
        .view
        .window
        .width;
    assert!(python_json(&huge) == "1e+300");
}

#[test]
fn unit_the_file_has_the_line_endings_python_writes_on_this_system() {
    let s = Settings::default();
    let windows = to_file_text(&s, "\r\n");
    assert_eq!(windows.replace("\r\n", "\n"), to_text(&s));
    assert!(!windows.replace("\r\n", "").contains('\n'));
    assert_eq!(to_file_text(&s, "\n"), to_text(&s));
    assert_eq!(NEWLINE, if cfg!(windows) { "\r\n" } else { "\n" });
}

#[test]
fn unit_types_learnt_since_a_file_was_saved_follow_its_other_on_loading() {
    let kinds = |value| loaded(value).stores.alert_kinds;
    // Saved by 0.18.0 or before: no known types listed, so Heroines Battle was learnt since.
    assert_eq!(
        kinds(json!({"stores": {"alert_kinds": ["Other"]}})),
        ["Heroines Battle", "Other"]
    );
    assert_eq!(
        kinds(json!({"stores": {"alert_kinds": ["Other"], "known_kinds": "x"}})),
        ["Heroines Battle", "Other"]
    );
    // Something else than a name among the known types is no type the app knew.
    assert_eq!(
        kinds(json!({"stores": {"alert_kinds": ["Other"], "known_kinds": [1]}})).len(),
        9
    );
    // Something else than names: Python kept it; here it takes its default, and the rest is kept.
    for chosen in [json!([1]), json!("Other")] {
        let s = loaded(json!({"stores": {"alert_kinds": chosen, "radius_km": 25}}));
        assert_eq!(s.stores.alert_kinds, Settings::default().stores.alert_kinds);
        assert_eq!(s.stores.radius_km, 25);
    }
    assert!(from_value(json!({"stores": 3})).is_err());
}

/// Ported from `tests/ui/test_updates_view.py`.
#[test]
fn test_a_fresh_settings_has_the_check_on() {
    let updates = Settings::default().updates;
    assert!(updates.check);
    assert_eq!(updates.skipped, "");
}
