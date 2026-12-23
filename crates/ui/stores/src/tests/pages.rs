/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:32.367726
+ Revised: 	2026/12/21 03:47:27.035556
*/

//! The tab served on a real, cloaked window, where the app's own window has it: beside the rail and under the header.

mod worlds;

use super::made_up::World;
use crate::StoresTab;
use bounty_board_settings::{SettingsRepository, testing::FakeSettings};
use bounty_board_ui_shared::{
    driver::{Inspect, serve},
    harness::{App as Harness, Launch},
    native::MadeUpPlace,
    tab::{MapTarget, Request, Tab},
};
use gpui::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px,
};
use serde_json::{Value, json};
use std::sync::Arc;

const STATE_ENV: &str = "BOUNTY_BOARD_TEST_STORES";
/// The key that has the page read again, as when the tab is shown anew.
pub const REFRESH: &str = "f5";

/// What the tab is found in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// Dragon Cards (12 of 16 in, ran entered) and Hobby Port's Pirates Party (full) near home, Dragon Cards' and
    /// Old Cards' events over;
    /// Coruña Duel Hall, 127 km away, is found once the radius reaches it.
    Listed,
    /// Nothing read yet, and never to be.
    Loading,
    /// As loading, with Dragon Cards' page saved open.
    LoadingStorePage,
    /// No home set.
    Homeless,
    /// As listed, while TCG+ is being searched.
    Searching,
    /// Dragon Cards' event alone, its store with neither a website nor a position.
    Quiet,
    /// Dragon Cards, a favourite, beside Hobby Port's cancelled event and Meeple's, gone from TCG+.
    Crossed,
    /// A home and nothing found, with store events turned off in Settings.
    Off,
    /// A home, and nothing found near it yet.
    NoneYet,
    /// Ran signed in and picked in the registered filter, entered nowhere.
    NoneRegistered,
    /// As listed, with only pre-releases alerting.
    KindOff,
    /// As listed, with no alert distance: only favourite stores alert.
    OnlyFavourites,
}

const ALL: [Found; 12] = [
    Found::Listed,
    Found::Loading,
    Found::LoadingStorePage,
    Found::Homeless,
    Found::Searching,
    Found::Quiet,
    Found::Crossed,
    Found::Off,
    Found::NoneYet,
    Found::NoneRegistered,
    Found::KindOff,
    Found::OnlyFavourites,
];

impl Found {
    fn asked_for() -> Self {
        let name = std::env::var(STATE_ENV).expect("the state the tab is found in");
        let mut all = ALL.into_iter();
        all.find(|found| format!("{found:?}") == name)
            .expect("a state by that name")
    }

    /// The page in this state, in a window of its own, once the cards say how many players are in.
    #[must_use]
    pub fn open(self) -> Harness {
        let launch = Launch::page("tests::pages::the_page");
        let app = Harness::drawn(launch.environment(STATE_ENV, format!("{self:?}")));
        if self.is_read() {
            app.wait_for("the cards read", |state| {
                let page = state.page();
                page["loaded"] == true && !page["cards"].to_string().contains("\"reading\":true")
            });
        }
        app
    }

    /// Whether the page reads what it is found in.
    fn is_read(self) -> bool {
        !matches!(self, Self::Loading | Self::LoadingStorePage)
    }

    fn world(self) -> World {
        match self {
            Self::Homeless => World::new(),
            Self::NoneYet => World::new().at_home(),
            Self::Off => {
                let world = World::new().at_home();
                world.settings(|settings| settings.stores.enabled = false);
                world
            }
            Self::Listed | Self::Loading => worlds::listed(),
            Self::LoadingStorePage => {
                let world = worlds::listed();
                world.settings(|settings| settings.view.stores.open_store = Some(7));
                world
            }
            Self::Searching => {
                let world = worlds::listed();
                world.data.search_under_way();
                world
            }
            Self::Quiet => worlds::quiet(),
            Self::Crossed => worlds::crossed(),
            Self::NoneRegistered => worlds::none_registered(),
            Self::KindOff | Self::OnlyFavourites => self.listed_but(),
        }
    }

    /// The listed world with this state's settings.
    fn listed_but(self) -> World {
        let world = worlds::listed();
        world.settings(|settings| {
            if self == Self::KindOff {
                settings.stores.alert_kinds = vec!["Pre-release".to_owned()];
            } else {
                settings.stores.alert_radius_km = 0;
            }
        });
        world
    }
}

#[test]
#[ignore = "the window the tests of `rendered` start"]
fn the_page() {
    serve("tests::pages::the_page", |window, cx| {
        cx.set_global(MadeUpPlace(None));
        let found = Found::asked_for();
        let world = found.world();
        let tab = cx.new(|cx| StoresTab::new(world.services(), window, cx));
        if found.is_read() {
            tab.update(cx, |tab, cx| tab.refresh(cx));
        }
        cx.subscribe(&tab, |page: &mut Page, _, request: &Request, cx| {
            page.asked.push(request.clone());
            cx.notify();
        })
        .detach();
        draw_when_saved(&world.settings, cx);
        read_again_on_refresh(cx);
        Page {
            tab,
            world,
            asked: Vec::new(),
            refreshes: 0,
        }
    });
}

/// A state is of the last frame drawn: what was saved is told with one of its own.
fn draw_when_saved(settings: &Arc<FakeSettings>, cx: &mut Context<Page>) {
    let (tell, saved) = async_channel::unbounded();
    settings.subscribe(Box::new(move |_| {
        tell.try_send(()).expect("the page hears")
    }));
    cx.spawn(
        async move |page, cx| {
            while saved.recv().await.is_ok() && page.update(cx, |_, cx| cx.notify()).is_ok() {}
        },
    )
    .detach();
}

/// Has the tab read again on [`REFRESH`], counting each time.
fn read_again_on_refresh(cx: &mut Context<Page>) {
    cx.observe_keystrokes(|page, event, _, cx| {
        if event.keystroke.key == REFRESH {
            page.refreshes += 1;
            page.tab.update(cx, |tab, cx| tab.refresh(cx));
        }
    })
    .detach();
}

/// The tab with the rail's and the header's room left free.
struct Page {
    tab: Entity<StoresTab>,
    world: World,
    /// What the tab asked of the window.
    asked: Vec<Request>,
    /// How many times the tab was asked to read again.
    refreshes: usize,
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

fn told_request(request: &Request) -> Value {
    match request {
        Request::ShowOnMap(MapTarget::Store {
            id,
            located,
            address,
        }) => {
            json!({"store": id, "located": located, "address": address})
        }
        other => json!(format!("{other:?}")),
    }
}

impl Inspect for Page {
    fn inspect(&self, window: &Window, cx: &App) -> Value {
        let mut told = self.tab.read(cx).inspect(window, cx);
        let settings = self.world.settings.current();
        let saved = &settings.view.stores;
        told["saved"] = json!({
            "query": saved.query, "favourites_only": saved.favourites_only, "show_past": saved.show_past,
            "types": saved.types, "open_store": saved.open_store, "registered": saved.registered,
            "open_details": saved.open_details, "more_details": saved.more_details, "radius_km": saved.radius_km,
            "history_open": saved.history_open, "favourite_stores": settings.stores.favourite_stores,
        });
        told["asked"] = self.asked.iter().map(told_request).collect();
        told["searches"] = json!(self.world.data.searches());
        told["refreshes"] = json!(self.refreshes);
        told["reading"] = json!(self.tab.read(cx).loader.busy());
        told
    }
}

/// Every made-up world can be built (the pages are served in another process, where a panic shows late).
#[test]
fn unit_every_state_of_the_page_has_a_world() {
    for found in ALL {
        let world = found.world();
        let _services = world.services();
    }
}
