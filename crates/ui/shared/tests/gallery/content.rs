/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:15.357862
+ Revised: 	2026/12/20 13:05:19.353263
*/

//! What content sits on: cards, panels, sections, parts that open, what stands in for nothing, and lists.

use super::frame::{any, assert_every_look};
use bounty_board_core::events::FieldChange;
use bounty_board_i18n::{t, t_with};
use bounty_board_ui_shared::{
    Icon, Located,
    controls::{
        CardList, Expandable, RowList, ScrollArea, badge, card, empty_state, loading_state, panel,
        section,
    },
    driver::{Inspect, serve},
    harness::{App as Harness, Notches},
    history::history_panel,
    style::{column, heading, note, row},
};
use gpui::{
    App, Context, Div, InteractiveElement, IntoElement, ListState, ParentElement, Render,
    ScrollHandle, Styled, UniformListScrollHandle, Window, div, px,
};
use jiff::Timestamp;
use serde_json::{Value, json};
use std::{cell::RefCell, collections::BTreeSet, rc::Rc};

const ROWS: usize = 5000;
const CARDS: usize = 400;

#[test]
#[ignore = "the window the other tests start"]
fn the_page() {
    serve("content::the_page", |_, _| Content {
        open: true,
        drawn: Rc::default(),
        page: ScrollHandle::new(),
        rows: UniformListScrollHandle::new(),
        cards: CardList::state(CARDS),
    });
}

struct Content {
    /// Whether the expandable part is open.
    open: bool,
    /// The rows drawn since the window opened.
    drawn: Rc<RefCell<BTreeSet<usize>>>,
    page: ScrollHandle,
    rows: UniformListScrollHandle,
    cards: ListState,
}

impl Inspect for Content {
    fn inspect(&self, _: &Window, _: &App) -> Value {
        let drawn = self.drawn.borrow();
        let most = f32::from(self.cards.max_offset_for_scrollbar().height);
        json!({"open": self.open, "drawn": drawn.len(), "last": drawn.last(), "cards": most})
    }
}

impl Content {
    fn left(&self, cx: &Context<Self>) -> Div {
        let changes: [(Timestamp, FieldChange); 0] = [];
        let title = t("settings.alerts.title");
        let open = Expandable::new("details", t("alerts.show_details"), self.open)
            .on_toggle(cx.listener(|page, _, _, cx| {
                page.open = !page.open;
                cx.notify();
            }))
            .child(note(t("card.tcg_plus_tip"), cx));
        column()
            .gap(px(12.0))
            .p(px(16.0))
            .child(
                card(cx)
                    .child(
                        row()
                            .justify_between()
                            .gap_2()
                            .child(heading("Championship 26-27 Wave 2"))
                            .child(badge("12", cx)),
                    )
                    .child(note(t("card.going_tip"), cx))
                    .child(panel(cx).child(t("stores.details_tip")))
                    .child(open)
                    .child(Expandable::new("closed", t("card.prizes"), false))
                    .child(history_panel("no-history", &changes, cx)),
            )
            .child(
                section(&title, None, cx)
                    .child(t("settings.alerts.reminders"))
                    .located("section-plain"),
            )
            .child(
                section(&title, Some(t("settings.locked")), cx)
                    .child(t("settings.alerts.changes"))
                    .located("section-noted"),
            )
            .child(card(cx).child(empty_state(t("events.empty"), Icon::InboxOutlined, cx)))
            .child(card(cx).child(loading_state(cx)))
    }

    fn right(&self) -> Div {
        let drawn = Rc::clone(&self.drawn);
        let rows = RowList::new("rows", &self.rows, ROWS, move |range, _, cx| {
            drawn.borrow_mut().extend(range.clone());
            let row = |at: usize| {
                let words = t_with("settings.stores.store_id", &[("id", &at)]);
                let line = row()
                    .w_full()
                    .h(px(28.0))
                    .px_2()
                    .justify_between()
                    .child(words);
                any(line.child(note("Vigo", cx)))
            };
            range.map(row).collect()
        });
        let cards = CardList::new("cards", &self.cards, |at, _, cx| {
            let lines = (0..=at % 3).map(|_| note(t("settings.stores.enabled"), cx));
            let words = t_with("settings.stores.store_id", &[("id", &at)]);
            any(div()
                .pb_2()
                .child(card(cx).child(heading(words)).children(lines)))
        });
        let half = |list: gpui::AnyElement| column().flex_1().min_h_0().child(list);
        column()
            .h_full()
            .p(px(16.0))
            .gap(px(12.0))
            .child(half(any(rows)))
            .child(half(any(cards)))
    }
}

impl Render for Content {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let left = ScrollArea::new("page", &self.page).child(self.left(cx));
        let left = column().w_1_2().h_full().child(left);
        div()
            .id("content")
            .flex()
            .size_full()
            .child(left)
            .child(self.right().w_1_2())
    }
}

fn open() -> Harness {
    Harness::page("content::the_page")
}

#[test]
fn rendered_content_in_every_state() {
    let app = open();
    assert_every_look(&app, "content");
    app.close();
}

#[test]
fn rendered_a_part_opens_and_closes_under_its_title() {
    let app = open();
    let card_below = |app: &Harness| app.state().whole("page").expect("drawn");
    let before = card_below(&app);
    for open in [false, true] {
        app.click("details");
        app.wait_for("the other state", |state| state.page()["open"] == open);
    }
    assert_eq!(card_below(&app), before);
    app.close();
}

#[test]
fn rendered_a_long_list_draws_only_what_is_in_sight() {
    let app = open();
    let drawn = |app: &Harness| app.state().page()["drawn"].as_u64().expect("a number");
    let start = drawn(&app);
    assert!((5..60).contains(&start), "{start} of {ROWS} rows drawn");
    app.wheel("rows", Notches::Down(3));
    app.wait_for("more rows", |state| {
        state.page()["drawn"].as_u64() > Some(start)
    });
    assert!(drawn(&app) < 200, "still only those passed");
    app.close();
}

/// The bar of a list is dragged from one end to the other.
#[test]
fn rendered_the_bar_of_a_list_drags_it_to_the_end() {
    let app = open();
    let place = app.state().whole("rows").expect("drawn");
    let bar = place.left + place.width - 6.0;
    app.drag(
        (bar, place.top + 6.0),
        (bar, place.top + place.height + 50.0),
    );
    app.wait_for("the last row", |state| state.page()["last"] == ROWS - 1);
    app.close();
}

#[test]
fn rendered_cards_of_any_height_scroll_under_the_wheel_and_the_bar() {
    let app = open();
    let place = app.state().whole("cards").expect("drawn");
    let bar = place.left + place.width - 6.0;
    app.drag(
        (bar, place.top + 6.0),
        (bar, place.top + place.height + 50.0),
    );
    assert_every_look(&app, "cards_end");
    app.close();
}

/// At another width the list forgot the height of the cards out of sight, and its bar was the wrong length.
#[test]
fn regression_the_bar_of_the_cards_is_right_after_a_resize() {
    let app = open();
    let most = |app: &Harness| app.state().page()["cards"].as_f64().expect("a number");
    let wide = most(&app);
    app.resize(760.0, 820.0);
    let narrow = most(&app);
    assert!(
        narrow > 30_000.0 && (narrow - wide).abs() < wide / 4.0,
        "{wide} {narrow}"
    );
    app.close();
}

#[test]
fn rendered_a_section_shows_a_note_only_when_given_one() {
    let app = open();
    let state = app.state();
    let tall = |name: &str| state.whole(name).expect("drawn").height;
    let (plain, noted) = (tall("section-plain"), tall("section-noted"));
    assert!(noted > plain + 20.0, "{noted} and {plain}");
    app.close();
}
