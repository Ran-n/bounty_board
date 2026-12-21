/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:10.702794
+ Revised: 	2026/12/21 05:08:37.502944
*/

//! The tab served on a real, cloaked window, where the app's own window has it: beside the rail and under the header.

use super::made_up::{World, ana_and_bo};
use super::shown::{drawn_pictures, listed};
use crate::TournamentsTab;
use bounty_board_core::{events::FieldChange, pictures::ImageSource, testing::start};
use bounty_board_settings::{HomeLocation, SettingsRepository};
use bounty_board_ui_shared::{
    driver::{Inspect, serve},
    harness::{App as Harness, Launch},
    pictures,
    tab::{Request, Tab},
};
use gpui::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px,
};
use jiff::SignedDuration;
use serde_json::{Value, json};
use std::{path::PathBuf, sync::Arc};

const STATE_ENV: &str = "BOUNTY_BOARD_TEST_TOURNAMENTS";
/// Where the saved copies of the prize pictures are, for [`Found::Saved`].
pub const SAVED_ENV: &str = "BOUNTY_BOARD_TEST_SAVED_PICTURES";

/// What the tab is found in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// Seven tournaments in four months, Ana and Bo saved, every region followed and a home set.
    Listed,
    /// The same, Porto's players' strip and history left open.
    Opened,
    /// The same, Porto's prizes left open, their pictures drawn.
    Prizes,
    /// The same with no player saved.
    NoPlayers,
    /// The same, the prize pictures saved on this PC (in the folder [`SAVED_ENV`] names).
    Saved,
    /// Nothing read yet, and never to be.
    Loading,
    /// A site without tournaments.
    Empty,
    /// The same as [`Self::Listed`], "Show past" on and "Spain" searched: Madrid, over, and Vigo's Treasure Cup with
    /// its note on registering.
    PastShown,
    /// The same, "Show removed" on and "ly" searched: Lyon's long venue and Milan, gone from the site.
    RemovedShown,
}

const ALL: [Found; 9] = [
    Found::PastShown,
    Found::RemovedShown,
    Found::Listed,
    Found::Opened,
    Found::Prizes,
    Found::NoPlayers,
    Found::Saved,
    Found::Loading,
    Found::Empty,
];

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

    /// The world of this state.
    fn world(self) -> World {
        let mut world = World::new(if self == Self::Empty {
            Vec::new()
        } else {
            listed()
        });
        if self == Self::Saved {
            let folder =
                PathBuf::from(std::env::var(SAVED_ENV).expect("the saved pictures' folder"));
            world.image = Arc::new(move |url: &str| {
                if url.ends_with("/playmat.webp") {
                    ImageSource::File(folder.join("playmat.png"))
                } else {
                    ImageSource::Url(url.to_owned())
                }
            });
        }
        if self != Self::NoPlayers {
            world.data.players_are(ana_and_bo());
        }
        let change = FieldChange {
            field: "venue".to_owned(),
            old: "Hall A".to_owned(),
            new: "Hall B".to_owned(),
        };
        let changed = vec![(start() - SignedDuration::from_hours(30), change)];
        world.data.changed(1, changed.clone());
        world.data.changed(2, changed);
        world
            .settings
            .update(&mut |settings| self.settle(settings))
            .expect("settings that save");
        world
    }

    fn settle(self, settings: &mut bounty_board_settings::Settings) {
        settings.regions = vec!["*".to_owned()];
        settings.home = HomeLocation {
            label: "Vigo".to_owned(),
            latitude: Some(42.24),
            longitude: Some(-8.72),
        };
        let open = &mut settings.view.regionals;
        match self {
            Self::Opened => (open.players_open, open.expanded) = (vec![1], vec![1]),
            Self::Prizes | Self::Saved => open.prizes_open = vec![1],
            Self::PastShown => {
                "Spain".clone_into(&mut open.query);
                open.show_past = true;
            }
            Self::RemovedShown => {
                "ly".clone_into(&mut open.query);
                open.show_removed = true;
            }
            _ => {}
        }
    }
}

#[test]
#[ignore = "the window the tests of `rendered` start"]
fn the_page() {
    serve("tests::pages::the_page", |window, cx| {
        let found = Found::asked_for();
        pictures::read_with(Arc::new(drawn_pictures()), cx);
        let world = found.world();
        let tab = cx.new(|cx| TournamentsTab::new(world.services(), window, cx));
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
    tab: Entity<TournamentsTab>,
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
        let saved = self.world.settings.current().view.regionals.clone();
        told["saved"] = json!({
            "query": saved.query, "regions": saved.regions, "types": saved.types, "show_past": saved.show_past,
            "prizes_open": saved.prizes_open, "players_open": saved.players_open, "expanded": saved.expanded,
        });
        told["asked"] = json!(self.asked);
        told["going"] = json!(self.world.data.going());
        told["calendars"] = json!(*self.world.data.calendars.lock().expect("the calendars"));
        told
    }
}
