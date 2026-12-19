/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:02.005156
+ Revised: 	2026/12/15 13:30:39.950308
*/

//! Ported from `tests/domain/test_events.py` and `tests/domain/test_geo.py`.

use crate::events::{
    EVENT_LEVELS, EventPage, OTHER_TOURNAMENT, city_of, event_level, normalize, tournament_type,
};
use crate::geo::{Coordinates, distance_km};

#[test]
fn test_city_of() {
    let cases = [
        (
            "Lee Valley Athletics Centre, Meridian Way, London, UK",
            "London, UK",
        ),
        (
            "Indiana Convention Center, 200 South Capitol Avenue, Suite 300, Indianapolis, IN 46225, USA.",
            "Indianapolis, USA",
        ),
        (
            "PVA EXPO PRAHA, Beranových 667, 199 00 Praha 9, Czechia",
            "Praha, Czechia",
        ),
        ("Westin, Krsnjavoga, Zagreb, Croatia", "Zagreb, Croatia"),
        ("Somewhere", "Somewhere"),
        ("", ""),
    ];
    for (venue, city) in cases {
        assert_eq!(city_of(venue), city, "{venue}");
    }
}

#[test]
fn test_normalize_collapses_space_and_case() {
    assert_eq!(
        normalize("  PPG  Event\tManagement "),
        "ppg event management"
    );
}

#[test]
fn test_tournament_type_from_page_title() {
    let cases = [
        ("Championship 26-27 Regionals Season 2", "Regional"),
        ("Treasure Cup December 2026", "Treasure Cup"),
        ("Large Scale Extra Grand Battle 2026", "Extra Grand Battle"),
        ("CS26-27 Store Championship October", OTHER_TOURNAMENT),
        ("", OTHER_TOURNAMENT),
    ];
    for (title, kind) in cases {
        assert_eq!(tournament_type(title), kind, "{title}");
    }
}

const LEVELS: [(&str, &str, &str); 15] = [
    (
        "CS26-27 Store Championship October (Season 2)",
        "Tournament",
        "store",
    ),
    ("Store Tournament 2026 Vol. 4", "Tournament", "store"),
    (
        "Extra Grand Battle for Stores 2026 September-October",
        "Tournament",
        "store",
    ),
    (
        "Pirates Party 2026 Vol. 3",
        "Regularly Held, Beginner",
        "store",
    ),
    (
        "Pirates League: ONE PIECE CARD GAME Official Shop Edition 2026",
        "Official Shop Only, Tournament",
        "official_shop",
    ),
    (
        "Championship 26-27 Regionals Season 2",
        "Tournament",
        "regional",
    ),
    (
        "Championship 26-27 Regionals Season 2 Side Event Prize Wall",
        "Tournament",
        "regional",
    ),
    ("Treasure Cup December 2026", "Tournament", "regional"),
    (
        "Large Scale Extra Grand Battle 2026",
        "OFFICIAL EVENTS, Tournament",
        "regional",
    ),
    ("Championship 26-27 Finals Season 2", "Tournament", "major"),
    (
        "Championship 26-27 S1 Last Chance Qualifier",
        "Tournament",
        "major",
    ),
    (
        "BANDAI CARD GAMES Fest 26-27 in LONDON",
        "OFFICIAL EVENTS, Tournament",
        "major",
    ),
    ("Spiel Essen 2026", "Convention Event, Demo", "convention"),
    (
        "ONE PIECE CARD GAME MALL TOUR 2026",
        "Convention Event, Demo",
        "convention",
    ),
    ("Something new", "Demo", "other"),
];

#[test]
fn test_event_level_from_title_and_kinds() {
    for (title, kind, level) in LEVELS {
        assert!(EVENT_LEVELS.contains(&level));
        let page = EventPage {
            url: "u".to_owned(),
            title: title.to_owned(),
            kind: kind.to_owned(),
            period: String::new(),
        };
        assert_eq!(event_level(&page), level, "{title}");
    }
}

const MADRID: Coordinates = Coordinates {
    latitude: 40.4168,
    longitude: -3.7038,
};
const PARIS: Coordinates = Coordinates {
    latitude: 48.8566,
    longitude: 2.3522,
};

#[test]
fn test_known_distance() {
    assert!((distance_km(MADRID, PARIS) - 1053.0).abs() <= 5.0);
}

#[test]
fn test_zero_and_symmetry() {
    assert_eq!(distance_km(PARIS, PARIS).to_bits(), 0.0_f64.to_bits());
    let (there, back) = (distance_km(MADRID, PARIS), distance_km(PARIS, MADRID));
    assert!((there - back).abs() <= there * 1e-6);
}

#[test]
fn test_antipodes_are_half_circumference() {
    let half = distance_km(Coordinates::new(0.0, 0.0), Coordinates::new(0.0, 180.0));
    assert!((half - 20015.0).abs() <= 5.0);
}
