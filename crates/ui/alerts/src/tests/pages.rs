/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:46:39.183026
+ Revised: 	2026/12/21 01:46:39.183026
*/

//! The tab served on a real, cloaked window, where the app's own window has it: beside the rail and under the header.

use super::made_up::{World, many};
use crate::AlertsTab;
use bounty_board_settings::{SettingsRepository, testing::FakeSettings};
use bounty_board_ui_shared::{
    driver::{Inspect, serve},
    harness::{App as Harness, Launch},
    tab::{Request, Tab},
};
use gpui::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px,
};
use serde_json::{Value, json};
use std::sync::Arc;

const STATE_ENV: &str = "BOUNTY_BOARD_TEST_ALERTS";

/// What the tab is found in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// A log of every look, the summary and Porto's alert left open.
    Listed,
    /// Nothing read yet, and never to be.
    Loading,
    /// Nothing logged.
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
        world.data.names(&[(3, "ana_op")]);
        let saved = world
            .settings
            .update(&mut |settings| settings.view.alerts.open = vec![1, 2]);
        saved.expect("settings that save");
        world
            .services()
            .browsers
            .choose("Brave")
            .expect("settings that save");
        let tab = cx.new(|cx| AlertsTab::new(world.services(), window, cx));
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
    tab: Entity<AlertsTab>,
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
        let settings: &Arc<FakeSettings> = &self.world.settings;
        told["saved"] = json!({ "open": settings.current().view.alerts.open });
        told["asked"] = json!(self.asked);
        told["unread"] = json!(self.world.data.unread());
        told["sent"] = json!(self.world.data.sent.lock().expect("what was sent").len());
        told
    }
}
