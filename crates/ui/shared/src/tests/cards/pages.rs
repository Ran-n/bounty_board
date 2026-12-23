/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:33.094722
+ Revised: 	2026/12/20 17:50:21.750874
*/

//! The cards served on real windows, for the tests of `rendered`: store events in the state a test asks for, and a
//! tournament with its panels.

use super::{
    asked,
    made_up::{ANA, RAN, World, dragon_page, hobby_port, hours_from_start},
    tab::StoreCards,
    tournaments::Tournaments,
};
use crate::{
    driver::{Inspect, serve},
    harness::{App as Harness, Launch},
    native::MadeUpPlace,
    pictures,
    tournament::ImageOf,
};
use bounty_board_core::{pictures::ImageSource, testing::FakePictureReader};
use bounty_board_entries::{EntryOutcome, EntryResult, Question, QuestionKind, Questionnaire};
use bounty_board_settings::{
    Browsers,
    testing::{FakeBrowserCatalog, FakeSettings},
};
use bounty_board_stores::{
    EventStatus, StoreEvent, StoreEventDetails,
    testing::{store_event, store_event_details},
};
use gpui::{App, Window};
use serde_json::{Value, json};
use std::{collections::BTreeSet, io::Cursor, rc::Rc, sync::Arc, time::Duration};

const STATE_ENV: &str = "BOUNTY_BOARD_TEST_CARDS";

/// What the store events' cards are found in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// ran is in event 1; event 2 opens in an hour and ran is armed for it. No entry sent is ever answered.
    Entries,
    /// Both events ask a questionnaire, and no entry sent is ever answered.
    Asking,
    /// Both events ask a questionnaire.
    Required,
    /// ran is in Hobby Port's event, which clashes with Dragon Cards'.
    Clash,
    /// Nobody is signed in; event 1 has a page and event 2 none.
    Nobody,
    /// A full event, a lottery that hides its places, and a page that never comes.
    Pages,
}

const FOUND: [Found; 6] = [
    Found::Entries,
    Found::Asking,
    Found::Required,
    Found::Clash,
    Found::Nobody,
    Found::Pages,
];

impl Found {
    /// The cards in this state, in a window of their own.
    #[must_use]
    pub fn open(self) -> Harness {
        let launch = Launch::page("tests::cards::pages::the_store_page");
        let app = Harness::drawn(launch.environment(STATE_ENV, format!("{self:?}")));
        if self != Self::Pages {
            app.wait_for("the cards' counts", |state| {
                state.page()["working"] == false
            });
        }
        app
    }

    fn asked_for() -> Self {
        let name = std::env::var(STATE_ENV).expect("the state the cards are found in");
        let mut all = FOUND.into_iter();
        all.find(|found| format!("{found:?}") == name)
            .expect("a state by that name")
    }

    fn world(self) -> World {
        match self {
            Self::Entries => entries(),
            Self::Asking => {
                let world = asking();
                world.hold_registers();
                world
            }
            Self::Required => asking(),
            Self::Clash => clash(),
            Self::Nobody => World::new(&[]).with_pages(),
            Self::Pages => store_pages(),
        }
    }
}

fn entries() -> World {
    let world = World::both().with_pages();
    let opens = Some(hours_from_start(1));
    let lottery = StoreEvent {
        store_name: "Kraken Games".to_owned(),
        entry_fee: None,
        lottery: true,
        ..store_event(3)
    };
    world.list(vec![
        store_event(1),
        StoreEvent {
            registration_opens_at: opens,
            ..hobby_port()
        },
        lottery,
    ]);
    world.api.with(|state| {
        let entered = ("bnid-1".to_owned(), BTreeSet::from([1]));
        state.entries.extend([entered]);
        let opening = bounty_board_entries::EntryConditions::opening(hours_from_start(1));
        state.conditions_for.insert(2, opening);
    });
    world.entries.refresh(None);
    let refused = world.auto.arm(RAN, 2).expect("TCG+ asked");
    assert_eq!(refused, None, "armed");
    world.hold_registers();
    world
}

fn asking() -> World {
    let world = World::both();
    asked::ask(&world, 1, asked::all_kinds());
    let long = "How many store tournaments have you played in since the season began, counting the ones at other stores?";
    let number = Question::new(21, QuestionKind::Number, long);
    let leader = Question::new(22, QuestionKind::Text, "Your leader").required();
    let asks = Questionnaire::new(vec![number, leader], "");
    asked::ask(&world, 2, asks);
    world
}

fn clash() -> World {
    let world = World::both();
    world.api.with(|state| {
        let entered = ("bnid-1".to_owned(), BTreeSet::from([2]));
        state.entries.extend([entered]);
        state.answer = EntryResult::new(EntryOutcome::TimeClash);
    });
    world
}

fn store_pages() -> World {
    let world = World::new(&[ANA]);
    let full = StoreEventDetails {
        applicants: 16,
        full: true,
        status: EventStatus::Closed,
        ..dragon_page()
    };
    let lottery = StoreEventDetails {
        applicants: 40,
        capacity: None,
        lottery: true,
        status: EventStatus::Drawn,
        registration_opens_at: None,
        ..store_event_details(2)
    };
    world.pages.known.set(1, Ok(full));
    world.pages.known.set(2, Ok(lottery));
    world.pages.before(|id| {
        if id == 3 {
            std::thread::sleep(Duration::from_secs(300));
        }
    });
    let waiting = StoreEvent {
        store_name: "Kraken Games".to_owned(),
        ..store_event(3)
    };
    world.list(vec![store_event(1), hobby_port(), waiting]);
    world.change(|views| views[1].favourite = true);
    world
}

#[test]
#[ignore = "the window the tests of `rendered` start"]
fn the_store_page() {
    serve("tests::cards::pages::the_store_page", |window, cx| {
        cx.set_global(MadeUpPlace(None));
        pictures::read_with(Arc::new(drawn_pictures()), cx);
        StoreCards::new(&Rc::new(Found::asked_for().world()), window, cx)
    });
}

impl Inspect for StoreCards {
    fn inspect(&self, _: &Window, cx: &App) -> Value {
        self.told(cx)
    }
}

#[test]
#[ignore = "the window the tests of `rendered` start"]
fn the_tournament_page() {
    serve("tests::cards::pages::the_tournament_page", |_, cx| {
        pictures::read_with(Arc::new(drawn_pictures()), cx);
        let catalog = Arc::new(FakeBrowserCatalog::default());
        let browsers = Browsers::new(catalog, Arc::new(FakeSettings::default()));
        let image: ImageOf = Arc::new(|url: &str| ImageSource::Url(url.to_owned()));
        Tournaments::new((&[], &[]), &Arc::new(browsers), &image, cx)
    });
}

/// The tournament's card in a window of its own.
pub fn open_tournament() -> Harness {
    Harness::page("tests::cards::pages::the_tournament_page")
}

impl Inspect for Tournaments {
    fn inspect(&self, _: &Window, cx: &App) -> Value {
        let panels = self.panels.read(cx);
        let id = self.cup.id;
        let heard: Vec<String> = self
            .heard
            .iter()
            .map(|change| format!("{change:?}"))
            .collect();
        json!({
            "prizes": panels.prizes_open(id), "players": panels.players_open(id),
            "going": panels.going(id, &self.cup.going), "heard": heard,
        })
    }
}

/// The pictures at the pages' addresses: a wide one for the banner and the playmat, a tall one for its back. The
/// picture of the pack can't be read.
fn drawn_pictures() -> FakePictureReader {
    let picture = |url: &str, (width, height): (u32, u32)| {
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
            .expect("a demo picture");
        (url.to_owned(), png.into_inner())
    };
    FakePictureReader::with([
        picture("https://files.test/banner.png", (600, 150)),
        picture("https://img.test/playmat.webp", (320, 180)),
        picture("https://img.test/back.webp", (60, 84)),
    ])
}
