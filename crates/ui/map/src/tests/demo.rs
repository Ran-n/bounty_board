/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.417507
+ Revised: 	2026/12/21 02:55:58.947573
*/

//! The tournaments, store events and players of the tests, as the Python tests' worlds have them: `seeded` (Soon in
//! Porto on 10 October, Later in Bordeaux on 7-8 November, Far in Sydney on 20 October), `located` (each where it is),
//! `stocked` (Dragon Cards near home, its second event a week later and a third cancelled, Hobby Port in town, a store
//! without coordinates) and `with_cup` (a Regional in Porto and a Treasure Cup in Vigo).

use bounty_board_check::{RegionalView, StoreEventView};
use bounty_board_core::{
    dates::parse_date_range,
    events::Regional,
    geo::Coordinates,
    testing::{regional, start},
};
use bounty_board_events::prizes::PrizeTier;
use bounty_board_players::Player;
use bounty_board_stores::{
    StoreEvent,
    testing::{TOWN, store_event},
};
use jiff::SignedDuration;
use std::collections::BTreeSet;

pub const SOON: i64 = 1;
pub const LATER: i64 = 2;
pub const FAR: i64 = 3;
pub const PORTO: Coordinates = Coordinates {
    latitude: 41.15,
    longitude: -8.61,
};
pub const BORDEAUX: Coordinates = Coordinates {
    latitude: 44.84,
    longitude: -0.58,
};
pub const SYDNEY: Coordinates = Coordinates {
    latitude: -33.87,
    longitude: 151.21,
};
pub const VIGO: Coordinates = Coordinates {
    latitude: 42.24,
    longitude: -8.72,
};

/// `organizer`'s tournament on `date_text` at `venue`.
pub fn held(organizer: &str, date_text: &str, venue: &str) -> Regional {
    Regional {
        organizer: organizer.to_owned(),
        date_text: date_text.to_owned(),
        venue: venue.to_owned(),
        ..regional()
    }
}

/// A Regional as the board shows it, not located yet.
pub fn tournament(id: i64, changed: Regional) -> RegionalView {
    RegionalView {
        id,
        span: parse_date_range(&changed.date_text),
        regional: changed,
        first_seen: start(),
        removed_at: None,
        last_changed_at: None,
        registration_opens_at: None,
        coordinates: None,
        distance_km: None,
        price: None,
        prizes: vec![PrizeTier::new(
            "Champion",
            &["Promotion Playmat x1", "Trophy x1"],
        )],
        prize_pictures: Vec::new(),
        tournament: "Regional".to_owned(),
        country: String::new(),
        going: BTreeSet::new(),
    }
}

/// Soon, Later and Far, none located yet.
pub fn seeded() -> Vec<RegionalView> {
    let far = Regional {
        region: "Oceania".to_owned(),
        ..held("Far", "October 20, 2026", "Sydney, Australia")
    };
    vec![
        tournament(SOON, held("Soon", "October 10, 2026", "Porto, Portugal")),
        tournament(
            LATER,
            held("Later", "November 7-8, 2026", "Bordeaux, France"),
        ),
        tournament(FAR, far),
    ]
}

/// `views` with Porto, Bordeaux and Sydney where they are (as `locate` does in Python).
pub fn located(mut views: Vec<RegionalView>) -> Vec<RegionalView> {
    for view in &mut views {
        view.coordinates = match view.regional.venue.as_str() {
            "Porto, Portugal" => Some(PORTO),
            "Bordeaux, France" => Some(BORDEAUX),
            "Sydney, Australia" => Some(SYDNEY),
            "Vigo, Spain" => Some(VIGO),
            _ => view.coordinates,
        };
    }
    views
}

/// The seeded tournaments, located, with Bordeaux at `bordeaux`.
pub fn bordeaux_at(at: Coordinates) -> Vec<RegionalView> {
    let mut views = located(seeded());
    views[1].coordinates = Some(at);
    views
}

/// `event` as the board lists it.
pub fn listed(event: StoreEvent) -> StoreEventView {
    StoreEventView {
        event,
        distance_km: Some(1.3),
        favourite: false,
        first_seen: start(),
        removed_at: None,
        last_changed_at: None,
    }
}

/// Dragon Cards (events 1 and 2, and 3 cancelled), Hobby Port (4) in town and Nowhere (5), without coordinates.
pub fn stocked() -> Vec<StoreEventView> {
    let second = store_event(2);
    let events = [
        store_event(1),
        StoreEvent {
            starts_at: second
                .starts_at
                .checked_add(SignedDuration::from_hours(7 * 24))
                .expect("in range"),
            ..second
        },
        StoreEvent {
            cancelled: true,
            ..store_event(3)
        },
        StoreEvent {
            store_id: 30,
            store_name: "Hobby Port".to_owned(),
            coordinates: Some(TOWN),
            ..store_event(4)
        },
        StoreEvent {
            store_id: 50,
            store_name: "Nowhere".to_owned(),
            coordinates: None,
            ..store_event(5)
        },
    ];
    events.into_iter().map(listed).collect()
}

/// A Regional in Porto on 10 October and a Treasure Cup in Vigo on 12 December, both located.
pub fn with_cup() -> Vec<RegionalView> {
    let mut cup = tournament(5, held("Shop", "December 12, 2026", "Vigo, Spain"));
    cup.tournament = "Treasure Cup".to_owned();
    cup.regional.page_url = "https://example.test/events/treasure-cup.html".to_owned();
    located(vec![
        tournament(SOON, held("Soon", "October 10, 2026", "Porto, Portugal")),
        cup,
    ])
}

/// One tournament per land, every venue a few metres apart near Porto.
pub fn crowd(lands: usize) -> Vec<RegionalView> {
    (0..lands)
        .map(|at| {
            let mut view = tournament(
                i64::try_from(at).expect("few") + 10,
                held(
                    &format!("Org {at}"),
                    &format!("December {}, 2026", at + 1),
                    &format!("Venue {at}, Land {at}"),
                ),
            );
            #[expect(clippy::cast_precision_loss, reason = "a handful of venues")]
            let step = at as f64 * 0.0003;
            view.coordinates = Some(Coordinates::new(41.15 + step, -8.61));
            view
        })
        .collect()
}

/// Ana (`ana_op`) and Bo, saved.
pub fn ana_and_bo() -> Vec<Player> {
    let ana = Player {
        id: Some(3),
        first_name: "Ana".to_owned(),
        username: "ana_op".to_owned(),
        country: "Spain".to_owned(),
        ..Player::default()
    };
    let bo = Player {
        id: Some(4),
        first_name: "Bo".to_owned(),
        ..Player::default()
    };
    vec![ana, bo]
}
