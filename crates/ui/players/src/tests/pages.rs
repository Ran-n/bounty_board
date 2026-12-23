/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:36.028755
+ Revised: 	2026/12/20 17:48:28.041694
*/

//! The tab served on a real, cloaked window, where the app's own window has it: beside the rail and under the header.

use super::{guarded::Guarded, world::World};
use crate::PlayersTab;
use bounty_board_settings::Switch;
use bounty_board_ui_shared::{
    driver::{Inspect, serve},
    harness::{App as Harness, Launch},
    tab::Tab,
};
use gpui::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px,
};
use serde_json::{Value, json};
use std::{fs, path::PathBuf, sync::Arc};

const STATE_ENV: &str = "BOUNTY_BOARD_TEST_PLAYERS";

/// Who the tab finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    Nobody,
    /// A player with every field filled and nothing else, and an empty one.
    Two,
    /// One signed in, with both alerts on and two rules, one of them not ready yet.
    Everything,
    /// One whose alerts are on and have nowhere to go.
    NoAddress,
    /// One with a name too long for the header while it asks something and an email and a country too long for their
    /// fields, and another.
    LongName,
    /// More than fit in the window.
    Many,
}

const ALBA: [(&str, &str); 8] = [
    ("first_name", "Alba"),
    ("last_name", "Lago Abad"),
    ("username", "Estrela"),
    ("bandai_id", "0000123456"),
    ("email", "alba@example.test"),
    ("phone", "600 000 000"),
    ("birth_date", "2001-04-23"),
    ("country", "Spain"),
];

impl Found {
    fn asked_for() -> Self {
        let name = std::env::var(STATE_ENV).expect("who the tab finds");
        let all = [
            Self::Nobody,
            Self::Two,
            Self::Everything,
            Self::NoAddress,
            Self::LongName,
            Self::Many,
        ];
        let mut all = all.into_iter();
        all.find(|found| format!("{found:?}") == name)
            .expect("a state by that name")
    }

    /// The page in this state, in a window of its own, once the players are on it.
    #[must_use]
    pub fn open(self) -> Harness {
        self.open_holding(&[])
    }

    /// [`open`](Self::open), the calls named `held` waiting until [`let_go`].
    #[must_use]
    pub fn open_holding(self, held: &[&str]) -> Harness {
        let home = bounty_board_ui_shared::harness::scratch();
        for name in held {
            fs::write(home.path().join(format!("hold-{name}")), "").expect("a call to hold");
        }
        let launch = Launch::page("tests::pages::the_page");
        let app = Harness::start_in(home, launch.environment(STATE_ENV, format!("{self:?}")));
        let loading = held.contains(&"players");
        app.wait_for("the players", |state| {
            state.frame() > 0 && state.page()["loaded"] != loading
        });
        app
    }

    fn fill(self, world: &World) {
        match self {
            Self::Nobody => {}
            Self::Two => {
                let alba = world.player(&ALBA);
                let country = world.data.model.set_field(alba, "phone_country", "ES");
                country.expect("a country");
                world.player(&[]);
            }
            Self::Everything => everything(world),
            Self::NoAddress => {
                let id = world.player(&[("first_name", "Bo")]);
                turn_on(world, id);
            }
            Self::LongName => {
                world.player(&[
                    ("first_name", "Maximiliana Guadalupe Rosario"),
                    ("last_name", "Fernández-Villaverde Montenegro"),
                    ("username", "the_longest_username_there_is"),
                    ("email", "maximiliana.fernandez.villaverde@example.test"),
                    ("country", "Saint Helena, Ascension and Tristan da Cunha"),
                ]);
                world.player(&[("first_name", "Bo")]);
            }
            Self::Many => {
                for _ in 0..40 {
                    world.player(&[]);
                }
            }
        }
    }
}

fn turn_on(world: &World, id: i64) {
    for name in ["email_alerts", "telegram_alerts"] {
        let on = world.data.model.set_switch(id, name, Switch::On);
        on.expect("a switch");
    }
}

fn everything(world: &World) {
    let alba = world.player(&ALBA);
    let phone = world.data.model.set_field(alba, "phone_country", "ES");
    phone.expect("a country");
    let chat = world.data.model.set_field(alba, "telegram_chat_id", "4242");
    chat.expect("a chat");
    turn_on(world, alba);
    world.sign_in(alba, "token-2");
    let mut rule = world.data.model.add_rule(alba).expect("a rule");
    rule = crate::rules::with_kind(&rule, "Store Tournament");
    rule = crate::rules::with_day(&rule, 0);
    world.data.model.save_rule(&rule).expect("a changed rule");
    world.data.model.add_rule(alba).expect("a second rule");
}

/// Let the calls named `name` go on, in the window `app`, once it has handled every click posted before: one on what
/// is dimmed has no effect to wait for, and would find it undimmed again.
pub fn let_go(app: &Harness, name: &str) {
    app.picture();
    fs::remove_file(app.home().join(format!("hold-{name}"))).expect("a call held");
}

/// The calls named `name` wait from now on.
pub fn hold(app: &Harness, name: &str) {
    fs::write(app.home().join(format!("hold-{name}")), "").expect("a call to hold");
}

/// The calls named `name` fail from now on, as with a locked credential store.
pub fn fail(app: &Harness, name: &str) {
    fs::write(app.home().join(format!("fail-{name}")), "").expect("a call to fail");
}

#[test]
#[ignore = "the window the tests on a real one start"]
fn the_page() {
    serve("tests::pages::the_page", |window, cx| {
        let mut world = World::new();
        Found::asked_for().fill(&world);
        let mut guarded = Guarded::new(world.data.model.clone());
        let home = std::env::var_os("BOUNTY_BOARD_HOME").expect("a data folder");
        guarded.folder = Some(PathBuf::from(home));
        world.data = Arc::new(guarded);
        let tab = cx.new(|cx| PlayersTab::new(world.services(), window, cx));
        tab.update(cx, Tab::refresh);
        Page { tab, world }
    });
}

/// The tab with the rail's and the header's room left free.
struct Page {
    tab: Entity<PlayersTab>,
    world: World,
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
        let players = self.world.players();
        let stored: Vec<Value> = players
            .iter()
            .map(|player| {
                json!({
                    "id": player.id, "first_name": player.first_name, "email": player.email, "country": player.country,
                    "phone_country": player.phone_country, "birth_date": player.birth_date,
                    "email_alerts": player.email_alerts, "telegram_alerts": player.telegram_alerts,
                    "telegram_chat_id": player.telegram_chat_id,
                })
            })
            .collect();
        told["stored"] = json!(stored);
        let opened = self.world.window.with(|window| window.opened.clone());
        let opened = opened
            .iter()
            .map(|area| area.map(|area| [area.left, area.top, area.width, area.height]));
        told["opened_over"] = json!(opened.collect::<Vec<_>>());
        told
    }
}
