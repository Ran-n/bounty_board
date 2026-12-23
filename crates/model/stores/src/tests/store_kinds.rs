/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:05.980127
+ Revised: 	2026/12/15 15:07:05.980127
*/

//! `tests/domain/test_store_events.py`, its cases on the store event types and the store settings: which types
//! alert, at which distance, and how the settings keep them.

use crate::store_events::StoreEvent;
use crate::testing::store_event;
use bounty_board_core::store_event_kinds::{
    ALL_STORE_EVENT_KINDS, KINDS_KNOWN_UNTIL_0_18, OTHER_KIND, alert_kind, store_event_kind,
    store_event_kinds, upgrade_alert_kinds,
};
use bounty_board_settings::StoreEventSettings;
use bounty_board_settings::format::{from_value, to_value};
use serde_json::{Value, json};

const ST: &str = "Store Tournament";

fn round_trip(data: Value) -> Value {
    to_value(&from_value(data).expect("settings"))
}

fn kind_settings(alert_radius_km: i64, favourites: &[i64], kinds: &[&str]) -> StoreEventSettings {
    StoreEventSettings {
        alert_radius_km,
        favourite_stores: favourites.to_vec(),
        alert_kinds: kinds.iter().map(|k| (*k).to_owned()).collect(),
        ..StoreEventSettings::default()
    }
}

#[test]
fn test_favourite_stores_always_alert_others_by_distance() {
    let s = kind_settings(10, &[7], &ALL_STORE_EVENT_KINDS);
    assert!(s.alerts_for(7, Some(500.0), ST) && s.alerts_for(7, None, ST));
    assert!(s.alerts_for(8, Some(9.9), ST));
    assert!(!s.alerts_for(8, Some(10.1), ST) && !s.alerts_for(8, None, ST));
}

#[test]
fn test_alert_radius_zero_means_favourites_only() {
    let s = kind_settings(0, &[7], &ALL_STORE_EVENT_KINDS);
    assert!(!s.alerts_for(8, Some(0.1), ST) && s.alerts_for(7, Some(0.1), ST));
}

#[test]
fn test_every_store_event_type_alerts_by_default() {
    assert_eq!(
        StoreEventSettings::default().alert_kinds,
        ALL_STORE_EVENT_KINDS.map(str::to_owned)
    );
    assert_eq!(ALL_STORE_EVENT_KINDS.last(), Some(&OTHER_KIND));
    assert!(ALL_STORE_EVENT_KINDS.contains(&"Pre-release"));
}

#[test]
fn test_types_turned_off_never_alert_not_even_at_favourite_stores() {
    let s = kind_settings(10, &[7], &["Pre-release"]);
    assert!(!s.alerts_for(8, Some(1.0), ST) && !s.alerts_for(7, Some(1.0), ST));
    assert!(
        s.alerts_for(8, Some(1.0), "Pre-release") && s.alerts_for(7, Some(500.0), "Pre-release")
    );
    assert!(s.near_enough(7, Some(500.0)) && s.near_enough(8, Some(1.0)));
    assert!(!s.near_enough(8, Some(11.0)));
}

#[test]
fn test_no_type_picked_means_no_store_alerts() {
    let s = kind_settings(10, &[7], &[]);
    assert!(
        !ALL_STORE_EVENT_KINDS
            .iter()
            .any(|k| s.alerts_for(7, Some(0.0), k))
    );
}

#[test]
fn test_store_settings_survive_a_round_trip() {
    let data = round_trip(json!({"stores": {"radius_km": 50, "favourite_stores": [3, 9]}}));
    assert_eq!(data["stores"]["radius_km"], 50);
    assert_eq!(data["stores"]["favourite_stores"], json!([3, 9]));
    assert_eq!(data["stores"]["alert_radius_km"], 10);
    assert_eq!(data["view"]["stores"]["favourites_only"], false);
    assert_eq!(data["stores"]["alert_kinds"], json!(ALL_STORE_EVENT_KINDS));
}

#[test]
fn test_alert_types_survive_a_round_trip() {
    let saved =
        json!({"alert_kinds": ["Pirates Party", OTHER_KIND], "known_kinds": ALL_STORE_EVENT_KINDS});
    let data = round_trip(json!({ "stores": saved }));
    assert_eq!(
        data["stores"]["alert_kinds"],
        json!(["Pirates Party", OTHER_KIND])
    );
}

#[test]
fn test_series_title_gives_the_event_type() {
    let cases = [
        (
            "[October 2026] OP Store Tournament Event",
            "Store Tournament",
        ),
        (
            "CS26-27 Store Championship October (Season 2) [EU]",
            "Store Championship",
        ),
        ("Pirates Party 2026 Vol.3", "Pirates Party"),
        ("[Europe] Heroines Battle Vol.2 [EB-05]", "Heroines Battle"),
        (
            "ONE PIECE CARD GAME Extra Grand Battle for Stores 2026 September-October",
            "Extra Grand Battle",
        ),
        ("OP-14 Pre-Release Event", "Pre-release"),
        ("OP14 Prerelease", "Pre-release"),
        ("OP-14 Release Event", "Release Event"),
        ("Treasure Cup 2026", "Treasure Cup"),
        ("Standard Battle October", "Store Tournament"),
        ("Learn to play day", "Learn to play day"),
        ("Girls Cup 2026 Vol.1", "Girls Cup"),
        ("ONE PIECE CARD GAME Girls Cup - October", "Girls Cup"),
        ("[Official Shop] Kid's Cup", "Kid's Cup"),
        ("[October] Meet-up event [ID,MY,PH,SG]", "Meet-up event"),
        ("[Oct-Dec 2026] OP 8 PACKS BATTLE", "8 PACKS BATTLE"),
        ("Marineford Showdown May 2026", "Marineford Showdown"),
        ("Instant Event", "Instant Event"),
        ("[October 2026] (EU)", OTHER_KIND),
        ("", OTHER_KIND),
    ];
    for (series, kind) in cases {
        assert_eq!(store_event_kind(series), kind, "{series}");
        let event = StoreEvent {
            series: series.to_owned(),
            ..store_event(101)
        };
        assert_eq!(event.kind(), kind, "{series}");
    }
}

#[test]
fn test_types_present_come_known_first_then_named_a_to_z_other_last() {
    let series = [
        "Pirates Party 2026 Vol.3",
        "Learn to play day",
        "[October 2026] OP Store Tournament Event",
        "[October 2026] OP Store Tournament Event",
        "Girls Cup 2026",
        "[2026]",
    ];
    let kinds: Vec<String> = series
        .iter()
        .map(|s| {
            StoreEvent {
                series: (*s).to_owned(),
                ..store_event(1)
            }
            .kind()
        })
        .collect();
    assert_eq!(
        store_event_kinds(kinds.iter().map(String::as_str)),
        [
            ST,
            "Pirates Party",
            "Girls Cup",
            "Learn to play day",
            OTHER_KIND
        ]
    );
    assert!(store_event_kinds([]).is_empty());
}

#[test]
fn test_types_named_from_their_title_alert_as_other() {
    assert_eq!(alert_kind("Girls Cup"), OTHER_KIND);
    assert_eq!(alert_kind("Pirates Party"), "Pirates Party");
    assert_eq!(alert_kind(OTHER_KIND), OTHER_KIND);
    let s = kind_settings(10, &[], &[OTHER_KIND]);
    assert!(s.kind_alerts("Girls Cup") && s.alerts_for(8, Some(1.0), "Girls Cup"));
    assert!(!s.kind_alerts(ST));
    assert!(!kind_settings(10, &[], &[ST]).kind_alerts("Girls Cup"));
}

#[test]
fn test_store_filters_round_trip_types_and_open_store() {
    let data =
        round_trip(json!({"view": {"stores": {"types": ["Pirates Party"], "open_store": 30}}}));
    assert_eq!(data["view"]["stores"]["types"], json!(["Pirates Party"]));
    assert_eq!(data["view"]["stores"]["open_store"], 30);
    assert_eq!(
        round_trip(json!({}))["view"]["stores"]["open_store"],
        Value::Null
    );
}

#[test]
fn test_heroines_battle_is_a_type_of_its_own_in_alerts() {
    assert_eq!(alert_kind("Heroines Battle"), "Heroines Battle");
    assert!(ALL_STORE_EVENT_KINDS.contains(&"Heroines Battle"));
    assert!(!KINDS_KNOWN_UNTIL_0_18.contains(&"Heroines Battle"));
}

#[test]
fn test_a_type_learnt_since_saving_follows_other() {
    assert!(
        upgrade_alert_kinds(&[ST, OTHER_KIND], &KINDS_KNOWN_UNTIL_0_18)
            .contains(&"Heroines Battle".to_owned())
    );
    assert_eq!(upgrade_alert_kinds(&[ST], &KINDS_KNOWN_UNTIL_0_18), [ST]);
}

#[test]
fn test_a_type_already_known_when_saving_is_left_as_chosen() {
    assert_eq!(
        upgrade_alert_kinds(&[ST, OTHER_KIND], &ALL_STORE_EVENT_KINDS),
        [ST, OTHER_KIND]
    );
}

#[test]
fn test_upgraded_types_keep_display_order_and_unknown_names() {
    let kinds = upgrade_alert_kinds(&[OTHER_KIND, "Gone Cup", ST], &KINDS_KNOWN_UNTIL_0_18);
    assert_eq!(kinds, [ST, "Heroines Battle", OTHER_KIND, "Gone Cup"]);
}

#[test]
fn test_settings_saved_before_known_kinds_existed_tick_the_new_type_with_other() {
    let old = from_value(json!({"stores": {"alert_kinds": [ST, OTHER_KIND]}})).expect("settings");
    assert!(old.stores.kind_alerts("Heroines Battle"));
    assert_eq!(
        old.stores.known_kinds,
        ALL_STORE_EVENT_KINDS.map(str::to_owned)
    );
    let without_other = from_value(json!({"stores": {"alert_kinds": [ST]}})).expect("settings");
    assert!(!without_other.stores.kind_alerts("Heroines Battle"));
}

#[test]
fn test_a_type_unticked_after_it_was_known_stays_unticked() {
    let saved = round_trip(
        json!({"stores": {"alert_kinds": [ST, OTHER_KIND], "known_kinds": ALL_STORE_EVENT_KINDS}}),
    );
    assert!(
        !from_value(saved)
            .expect("settings")
            .stores
            .kind_alerts("Heroines Battle")
    );
}

#[test]
fn test_settings_without_store_types_get_every_type() {
    let every = ALL_STORE_EVENT_KINDS.map(str::to_owned);
    assert_eq!(
        from_value(json!({})).expect("settings").stores.alert_kinds,
        every
    );
    let some = from_value(json!({"stores": {"radius_km": 5}})).expect("settings");
    assert_eq!(some.stores.alert_kinds, every);
}
