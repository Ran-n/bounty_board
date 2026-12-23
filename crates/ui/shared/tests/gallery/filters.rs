/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:15.552209
+ Revised: 	2026/12/20 11:59:39.692852
*/

//! What narrows and orders a list: chips, checklists, the order button and the filter by player.

use super::frame::{any, assert_every_look, line, page, specimens};
use bounty_board_check::list_controls::{ListOrder, PlayerFilter};
use bounty_board_core::option_filter::{OptionFilter, Toggle};
use bounty_board_i18n::{label, t};
use bounty_board_players::Player;
use bounty_board_ui_shared::{
    Icon,
    controls::{CheckMenu, Chip, ChipFilter, PlayerFilterWords, order_button, player_filter},
    driver::{Inspect, serve},
    harness::App as Harness,
};
use gpui::{App, Context, Div, IntoElement, ParentElement, Render, ScrollHandle, Window};
use serde_json::{Value, json};
use std::collections::HashMap;

#[test]
#[ignore = "the window the other tests start"]
fn the_page() {
    serve("filters::the_page", |_, _| Filters::new());
}

struct Filters {
    past: bool,
    types: OptionFilter,
    kinds: OptionFilter,
    order: ListOrder,
    going: PlayerFilter,
    nobody: PlayerFilter,
    scroll: ScrollHandle,
}

impl Filters {
    fn new() -> Self {
        let filter = |options: &[&str]| {
            let mut filter = OptionFilter::new(None);
            filter.set_options(options.iter().map(|&key| key.to_owned()).collect());
            filter
        };
        let mut going = PlayerFilter::new("");
        going.set_players(&players());
        Self {
            past: false,
            types: filter(&["regional", "major", "convention", "other"]),
            kinds: filter(&["decks", "boosters", "others"]),
            order: ListOrder::new(["soon", "published"], "published"),
            going,
            nobody: PlayerFilter::new(""),
            scroll: ScrollHandle::new(),
        }
    }

    fn chips(&self, cx: &Context<Self>) -> Div {
        let past = Chip::new("past", t("filter.show_past")).picked(self.past);
        let past = past.on_click(cx.listener(|page, _, _, cx| {
            page.past = !page.past;
            cx.notify();
        }));
        let off = |id: &'static str| Chip::new(id, t("filter.favourites_only")).enabled(false);
        let filter = ChipFilter::new("types", &self.types, |level| {
            t(&format!("events.level_{level}"))
        });
        let filter = filter.on_toggle(cx.listener(|page, key: &str, _, cx| {
            page.types.toggle(Toggle::of(key));
            cx.notify();
        }));
        specimens("Chips", cx)
            .child(line([
                any(past),
                any(off("chip-off")),
                any(off("chip-on-off").picked(true)),
            ]))
            .child(filter)
    }

    fn lists(&self, cx: &Context<Self>) -> Div {
        let counts = HashMap::from([("decks".to_owned(), 12), ("boosters".to_owned(), 3)]);
        let checks = CheckMenu::new("kinds", t("products.category"), &self.kinds, |kind| {
            label("product_category", kind)
        });
        let checks = checks
            .counts(&counts)
            .tooltip(t("products.category"))
            .on_toggle(cx.listener(|page, key: &str, _, cx| {
                page.kinds.toggle(Toggle::of(key));
                cx.notify();
            }));
        let icon = match self.order.current() {
            "soon" => Icon::EventOutlined,
            _ => Icon::NewReleasesOutlined,
        };
        let order = order_button("order", "events", self.order, icon);
        let order = order.on_click(cx.listener(|page, _, _, cx| {
            page.order.switch();
            cx.notify();
        }));
        specimens("Checklist and order", cx).child(line([any(checks), any(order)]))
    }

    fn people(&self, cx: &Context<Self>) -> Div {
        let words = || PlayerFilterWords {
            everything: t("filter.all"),
            anyone: t("card.going"),
            tooltip: t("card.going_tip"),
            needs_players: t("players.add"),
        };
        let works = player_filter("going", &self.going, words());
        let works = works.on_pick(cx.listener(|page, key: &str, _, cx| {
            page.going.pick(key);
            cx.notify();
        }));
        let greyed = player_filter("going-nobody", &self.nobody, words());
        specimens("Player filter", cx).child(line([any(works), any(greyed)]))
    }
}

fn players() -> [Player; 2] {
    [(1, "ran"), (2, "ana")].map(|(id, name)| Player {
        id: Some(id),
        username: name.to_owned(),
        ..Player::default()
    })
}

impl Inspect for Filters {
    fn inspect(&self, _: &Window, _: &App) -> Value {
        json!({
            "past": self.past, "types": self.types.saved(), "kinds": self.kinds.saved(),
            "order": self.order.current(), "going": self.going.value(),
        })
    }
}

impl Render for Filters {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let parts = vec![self.chips(cx), self.lists(cx), self.people(cx)];
        page(&self.scroll, parts)
    }
}

fn open() -> Harness {
    Harness::page("filters::the_page")
}

fn shows(app: &Harness, what: &str, value: &Value) {
    app.wait_for(what, |state| state.page()[what] == *value);
}

#[test]
fn rendered_filters_in_every_state() {
    let app = open();
    app.click("types-major");
    shows(&app, "types", &json!(["convention", "other", "regional"]));
    assert_every_look(&app, "filters");
    app.close();
}

#[test]
fn rendered_chips_pick_all_none_and_one() {
    let app = open();
    app.click("past");
    shows(&app, "past", &json!(true));
    app.click("chip-off");
    app.click("types-*");
    shows(&app, "types", &json!([]));
    app.click("types-major");
    shows(&app, "types", &json!(["major"]));
    app.click("types-*");
    shows(&app, "types", &Value::Null);
    app.close();
}

#[test]
fn rendered_a_checklist_stays_open_for_several_ticks() {
    let app = open();
    app.click("kinds");
    app.wait_for("the list", |state| state.visible("kinds-decks").is_some());
    app.click("kinds-decks");
    shows(&app, "kinds", &json!(["boosters", "others"]));
    app.click("kinds-others");
    shows(&app, "kinds", &json!(["boosters"]));
    assert!(app.state().visible("kinds-decks").is_some(), "still open");
    assert_every_look(&app, "checklist");
    app.click("kinds");
    app.wait_for("it closed", |state| state.whole("kinds-decks").is_none());
    app.close();
}

#[test]
fn rendered_a_click_on_the_order_button_switches_the_order() {
    let app = open();
    let width = |app: &Harness| app.state().whole("order").expect("drawn").width;
    let before = width(&app);
    app.click("order");
    shows(&app, "order", &json!("soon"));
    assert!(
        (width(&app) - before).abs() > 1.0,
        "it says the other order"
    );
    app.click("order");
    shows(&app, "order", &json!("published"));
    app.close();
}

#[test]
fn rendered_a_greyed_out_player_filter_does_not_open() {
    let app = open();
    app.click("going-nobody");
    app.click("going");
    let state = app.wait_for("the list", |state| state.visible("going-2").is_some());
    assert!(
        state.whole("going-nobody-").is_none(),
        "a greyed one doesn't open"
    );
    app.click("going-2");
    shows(&app, "going", &json!("2"));
    app.close();
}
