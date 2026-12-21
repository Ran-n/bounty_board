/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:50:33.927801
+ Revised: 	2026/12/20 16:31:47.883628
*/

//! The tab served on a real, cloaked window, where the app's own window has it: beside the rail and under the header.

use super::made_up::{World, many};
use crate::EventsTab;
use bounty_board_settings::{SettingsRepository, testing::FakeSettings};
use bounty_board_ui_shared::{
    driver::{Inspect, serve},
    harness::{App as Harness, Launch},
    tab::Tab,
};
use gpui::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px,
};
use serde_json::{Value, json};
use std::sync::Arc;

const STATE_ENV: &str = "BOUNTY_BOARD_TEST_EVENTS";

/// What the tab is found in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// Sixteen pages, two of them gone.
    Listed,
    /// Nothing read yet, and never to be.
    Loading,
    /// A site without events.
    Empty,
}

impl Found {
    fn asked_for() -> Self {
        let name = std::env::var(STATE_ENV).expect("the state the tab is found in");
        let mut all = [Self::Listed, Self::Loading, Self::Empty].into_iter();
        all.find(|found| format!("{found:?}") == name)
            .expect("a state by that name")
    }

    /// The page in this state, in a window of its own.
    #[must_use]
    pub fn open(self) -> Harness {
        let launch = Launch::page("tests::pages::the_page");
        Harness::drawn(launch.environment(STATE_ENV, format!("{self:?}")))
    }
}

#[test]
#[ignore = "the window the tests of `rendered` start"]
fn the_page() {
    serve("tests::pages::the_page", |window, cx| {
        let found = Found::asked_for();
        let world = World::new(if found == Found::Listed {
            many()
        } else {
            Vec::new()
        });
        world
            .services()
            .browsers
            .choose("Brave")
            .expect("settings that save");
        let tab = cx.new(|cx| EventsTab::new(world.services(), window, cx));
        if found != Found::Loading {
            tab.update(cx, |tab, cx| tab.refresh(cx));
        }
        draw_when_saved(&world.settings, cx);
        Page {
            tab,
            settings: world.settings,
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

/// The tab with the rail's and the header's room left free.
struct Page {
    tab: Entity<EventsTab>,
    settings: Arc<FakeSettings>,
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
        let saved = &self.settings.current().view.events;
        told["saved"] = json!({
            "query": saved.query, "show_removed": saved.show_removed, "order": saved.order,
            "levels": saved.levels,
        });
        told
    }
}
