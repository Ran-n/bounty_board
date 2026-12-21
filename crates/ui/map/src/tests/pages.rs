/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.903472
+ Revised: 	2026/12/21 04:15:44.780360
*/

//! The tab served on a real, cloaked window, where the app's own window has it: beside the rail and under the header.
//! Its tiles are made up ([`super::made_up_tiles`]) and its prize pictures drawn here: nothing is fetched.

use super::{
    demo::{
        LATER, PORTO, SOON, VIGO, ana_and_bo, bordeaux_at, held, located, seeded, stocked,
        tournament,
    },
    made_up::World,
};
use crate::MapTab;
use bounty_board_check::RegionalView;
use bounty_board_core::{geo::Coordinates, testing::FakePictureReader};
use bounty_board_events::prizes::PrizePicture;
use bounty_board_map::MAX_ZOOM;
use bounty_board_settings::{Settings, SettingsRepository};
use bounty_board_stores::{
    StoreEventDetails,
    testing::{NEAR, home, store_event_details},
};
use bounty_board_ui_shared::{
    driver::{Inspect, serve},
    harness::{App as Harness, Launch},
    pictures,
    tab::{Request, Tab},
};
use gpui::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px,
};
use serde_json::{Value, json};
use std::{io::Cursor, sync::Arc};

const STATE_ENV: &str = "BOUNTY_BOARD_TEST_MAP";

/// What the tab is found in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// Soon in Porto, Later in Bordeaux, Far in Sydney and a Treasure Cup in Vigo; home in Vigo, Ana and Bo saved.
    Pins,
    /// The same with the store events on: Dragon Cards near home (12 of its 16 players in) and Hobby Port in town, the
    /// camera left on them.
    Stores,
    /// The same as `Pins`, Porto's panel open with its prizes and players' strip.
    Tournament,
    /// The same as `Stores`, Dragon Cards' panel open with its first event's details.
    StorePanel,
    /// Porto and Bordeaux's venue on one spot, the list of the two open, the camera as close as it goes.
    Shared,
    /// `Pins`, home being picked.
    Picking,
    /// `Pins`, no tile to be had.
    TilesDown,
    /// Nothing read yet, and never to be.
    Loading,
    /// No tournament, no home.
    Empty,
}

const ALL: [Found; 9] = [
    Found::Pins,
    Found::Stores,
    Found::Tournament,
    Found::StorePanel,
    Found::Shared,
    Found::Picking,
    Found::TilesDown,
    Found::Loading,
    Found::Empty,
];

/// Bordeaux's venue 15 px from Porto's at the closest zoom.
const BESIDE_PORTO: Coordinates = Coordinates {
    latitude: 41.150_06,
    longitude: -8.61,
};

/// A wash of colour `width` by `height`, framed, as a PNG.
fn drawn((width, height): (u32, u32)) -> Vec<u8> {
    let drawn = image::RgbImage::from_fn(width, height, |x, y| {
        let edge = x < 3 || y < 3 || x + 3 >= width || y + 3 >= height;
        let part = |at: u32, of: u32| u8::try_from(at * 255 / of).unwrap_or(u8::MAX);
        image::Rgb(if edge {
            [250, 250, 250]
        } else {
            [part(x, width), 110, part(y, height)]
        })
    });
    let mut png = Cursor::new(Vec::new());
    drawn
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("a made-up picture");
    png.into_inner()
}

/// The prize pictures at their addresses.
fn drawn_pictures() -> FakePictureReader {
    FakePictureReader::with([
        (
            "https://img.test/playmat.webp".to_owned(),
            drawn((320, 180)),
        ),
        ("https://img.test/pack.webp".to_owned(), drawn((120, 160))),
    ])
}

/// The tournaments of every state but `Shared`, `Empty`: Porto's prizes have pictures.
fn tournaments() -> Vec<RegionalView> {
    let mut views = located(seeded());
    views[0].prize_pictures = vec![PrizePicture::new(
        "Promotion Playmat",
        &["https://img.test/playmat.webp"],
    )];
    let mut cup = tournament(5, held("Shop", "December 12, 2026", "Vigo, Spain"));
    cup.tournament = "Treasure Cup".to_owned();
    cup.coordinates = Some(VIGO);
    views.push(cup);
    views
}

impl Found {
    fn asked_for() -> Self {
        let name = std::env::var(STATE_ENV).expect("the state the tab is found in");
        ALL.into_iter()
            .find(|found| format!("{found:?}") == name)
            .expect("a state by that name")
    }

    /// The page in this state, in a window of its own.
    #[must_use]
    pub fn open(self) -> Harness {
        Harness::drawn(self.launch())
    }

    pub fn launch(self) -> Launch {
        Launch::page("tests::pages::the_page").environment(STATE_ENV, format!("{self:?}"))
    }

    fn stores_on(self) -> bool {
        matches!(self, Self::Stores | Self::StorePanel)
    }

    /// The world of this state.
    fn world(self) -> World {
        let views = match self {
            Self::Empty => Vec::new(),
            Self::Shared => bordeaux_at(BESIDE_PORTO),
            _ => tournaments(),
        };
        let world = World::new(
            views,
            if self.stores_on() {
                stocked()
            } else {
                Vec::new()
            },
        );
        world.data.with(|model| model.players = ana_and_bo());
        let page = StoreEventDetails {
            applicants: 12,
            capacity: Some(16),
            ..store_event_details(1)
        };
        world.pages.set(1, Ok(page));
        if self == Self::TilesDown {
            world.tiles.fail();
        }
        world
            .settings
            .update(&mut |settings| self.settle(settings))
            .expect("settings that save");
        world
    }

    fn settle(self, settings: &mut Settings) {
        if self != Self::Empty {
            settings.home = home();
        }
        let map = &mut settings.view.map;
        map.stores = self.stores_on();
        match self {
            Self::Tournament => {
                (map.selected, map.prizes_open, map.players_open) =
                    (Some(SOON), vec![SOON], vec![SOON]);
                // Left looking at Porto, as after a Map button: in sight beside the panel, even on a narrow window.
                (map.center_latitude, map.center_longitude, map.zoom) =
                    (Some(PORTO.latitude), Some(PORTO.longitude), Some(6.0));
            }
            Self::Stores => {
                // Left between Vigo and Pontevedra: Hobby Port stands alone with its label, Dragon Cards near home.
                (map.center_latitude, map.center_longitude, map.zoom) =
                    (Some(42.33), Some(-8.68), Some(11.5));
            }
            Self::StorePanel => {
                map.selected_store = Some(7);
                settings.view.stores.open_details = vec![1];
                (map.center_latitude, map.center_longitude, map.zoom) =
                    (Some(NEAR.latitude), Some(NEAR.longitude), Some(12.0));
            }
            Self::Shared => {
                map.shared_events = vec![SOON, LATER];
                (map.center_latitude, map.center_longitude) =
                    (Some(PORTO.latitude), Some(PORTO.longitude));
                map.zoom = Some(MAX_ZOOM);
            }
            _ => {}
        }
    }
}

#[test]
#[ignore = "the window the tests of `rendered` and `looks` start"]
fn the_page() {
    serve("tests::pages::the_page", |window, cx| {
        let found = Found::asked_for();
        pictures::read_with(Arc::new(drawn_pictures()), cx);
        let world = found.world();
        let tab = cx.new(|cx| MapTab::new(world.services(), window, cx));
        if found == Found::Picking {
            tab.update(cx, |tab, cx| tab.pick_home(cx));
        }
        if found != Found::Loading {
            tab.update(cx, |tab, cx| tab.refresh(cx));
        }
        cx.subscribe(&tab, |page: &mut Page, _, request: &Request, cx| {
            page.asked.push(format!("{request:?}"));
            cx.notify();
        })
        .detach();
        Page {
            tab,
            world,
            asked: Vec::new(),
        }
    });
}

/// The tab with the rail's and the header's room left free.
struct Page {
    tab: Entity<MapTab>,
    world: World,
    /// What the tab asked of the window.
    asked: Vec<String>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .pt(px(62.0))
            .pl(px(109.0))
            .pr(px(16.0))
            .pb(px(16.0))
            .child(self.tab.clone())
    }
}

impl Inspect for Page {
    fn inspect(&self, window: &Window, cx: &App) -> Value {
        let mut told = self.tab.read(cx).inspect(window, cx);
        let settings = self.world.settings.current();
        let saved = &settings.view.map;
        told["saved"] = json!({
            "stores": saved.stores, "regions": saved.regions, "types": saved.types, "selected": saved.selected,
            "selected_store": saved.selected_store, "prizes_open": saved.prizes_open,
            "players_open": saved.players_open, "shared_events": saved.shared_events,
            "open_details": settings.view.stores.open_details, "home": [settings.home.latitude, settings.home.longitude],
        });
        told["asked"] = json!(self.asked);
        told["calls"] = json!(self.world.api.with(|state| state.calls.clone()));
        told["searches"] = json!(self.world.data.with(|model| model.searches));
        told
    }
}
