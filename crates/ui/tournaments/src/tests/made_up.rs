/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:10.561643
+ Revised: 	2026/12/21 02:15:10.561643
*/

//! Tournaments that don't exist, as a site check would have stored them by 2026-10-04, and the players who go.

use super::fake::FakeTournaments;
use crate::Services;
use bounty_board_check::RegionalView;
use bounty_board_core::{
    dates::DateRange,
    events::Regional,
    pictures::ImageSource,
    testing::{FakeClock, REG_URL, regional, start},
};
use bounty_board_events::{PrizePicture, PrizeTier};
use bounty_board_players::Player;
use bounty_board_settings::{
    Browsers,
    testing::{FakeBrowserCatalog, FakeSettings},
};
use bounty_board_ui_shared::tournament::{ImageOf, PanelServices};
use jiff::civil::{Date, date};
use std::{collections::BTreeSet, sync::Arc};

/// The page of the Treasure Cup.
pub const CUP_URL: &str = "https://example.test/events/treasure-cup-dec-2026.html";

pub struct World {
    pub data: Arc<FakeTournaments>,
    pub settings: Arc<FakeSettings>,
    pub catalog: Arc<FakeBrowserCatalog>,
    pub clock: FakeClock,
    /// What a prize picture's address is drawn from: the address itself, unless the test says otherwise.
    pub image: ImageOf,
}

impl World {
    pub fn new(views: Vec<RegionalView>) -> Self {
        Self {
            data: Arc::new(FakeTournaments::new(views)),
            settings: Arc::default(),
            catalog: Arc::default(),
            clock: FakeClock::new(start()),
            image: Arc::new(|url: &str| ImageSource::Url(url.to_owned())),
        }
    }

    pub fn services(&self) -> Services {
        let browsers = Browsers::new(self.catalog.clone(), self.settings.clone());
        Services {
            data: self.data.clone(),
            panels: PanelServices {
                going: self.data.clone(),
                image: Arc::clone(&self.image),
                browsers: Arc::new(browsers),
            },
            settings: self.settings.clone(),
            clock: Arc::new(self.clock.clone()),
        }
    }
}

/// The prize table of the tournament page.
pub fn prizes() -> Vec<PrizeTier> {
    vec![
        PrizeTier::new("Participation", &["Booster Pack x6"]),
        PrizeTier::new(
            "Champion",
            &["Promotion Playmat x1", "Champion Card Set x1"],
        ),
    ]
}

/// Its pictures: the playmat's, and a pack no prize names.
pub fn pictures() -> Vec<PrizePicture> {
    vec![
        PrizePicture::new("Promotion Playmat", &["https://img.test/playmat.webp"]),
        PrizePicture::new(
            "Event Pack Vol.9",
            &["https://img.test/pack.webp", "https://img.test/card1.webp"],
        ),
    ]
}

/// A Regional of the tournament page, first seen as the clock starts, on `day`.
pub fn tournament(
    id: i64,
    (organizer, venue): (&str, &str),
    (day, text): (Date, &str),
) -> RegionalView {
    RegionalView {
        id,
        regional: Regional {
            organizer: organizer.to_owned(),
            venue: venue.to_owned(),
            date_text: text.to_owned(),
            ..regional()
        },
        span: Some(DateRange {
            start: day,
            end: day,
        }),
        first_seen: start(),
        removed_at: None,
        last_changed_at: None,
        registration_opens_at: None,
        coordinates: None,
        distance_km: None,
        price: None,
        prizes: prizes(),
        prize_pictures: pictures(),
        tournament: "Regional".to_owned(),
        country: String::new(),
        going: BTreeSet::new(),
    }
}

/// The three of the ported tests: Soon in Porto and Later in Bordeaux (Europe), Far in Sydney (Oceania).
pub fn seeded() -> Vec<RegionalView> {
    let later = tournament(
        2,
        ("Later", "Bordeaux, France"),
        (date(2026, 11, 7), "November 7-8, 2026"),
    );
    let mut far = tournament(
        3,
        ("Far", "Sydney, Australia"),
        (date(2026, 10, 20), "October 20, 2026"),
    );
    far.regional.region = "Oceania".to_owned();
    vec![
        tournament(
            1,
            ("Soon", "Porto, Portugal"),
            (date(2026, 10, 10), "October 10, 2026"),
        ),
        RegionalView {
            span: Some(DateRange {
                start: date(2026, 11, 7),
                end: date(2026, 11, 8),
            }),
            ..later
        },
        far,
    ]
}

/// Soon in Porto, and a Treasure Cup in Vigo on a page of its own.
pub fn with_cup() -> Vec<RegionalView> {
    let soon = tournament(
        1,
        ("Soon", "Porto, Portugal"),
        (date(2026, 10, 10), "October 10, 2026"),
    );
    let mut cup = tournament(
        2,
        ("Shop", "Vigo, Spain"),
        (date(2026, 12, 12), "December 12, 2026"),
    );
    cup.regional.page_url = CUP_URL.to_owned();
    cup.tournament = "Treasure Cup".to_owned();
    vec![soon, cup]
}

/// Ana, who has every detail of hers saved, and Bo, who goes by his name.
pub fn ana_and_bo() -> Vec<Player> {
    let ana = Player {
        id: Some(1),
        username: "ana_op".to_owned(),
        first_name: "Ana".to_owned(),
        country: "Spain".to_owned(),
        email: "ana@example.test".to_owned(),
        phone_country: "ES".to_owned(),
        phone: "600 000 000".to_owned(),
        ..Player::default()
    };
    let bo = Player {
        id: Some(2),
        first_name: "Bo".to_owned(),
        ..Player::default()
    };
    vec![ana, bo]
}

/// The tournament page's own address, which a card's "Event page" opens.
pub fn page_url() -> &'static str {
    REG_URL
}
