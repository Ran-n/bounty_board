/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 12:54:42.399392
+ Revised: 	2026/12/23 17:52:38.593960
*/

//! Text to be read that can be selected and copied: the changes of an event, and a text of several lines.

use super::frame::{assert_every_look, assert_every_look_once, page, specimens};
use bounty_board_core::events::FieldChange;
use bounty_board_ui_shared::{
    controls::{SelectableText, Tile, card, panel},
    driver::{Inspect, serve},
    harness::{App as Harness, Place},
    history::history_panel,
};
use gpui::{
    App, Context, IntoElement, ParentElement, Render, ScrollHandle, Styled, Window, div, px,
};
use jiff::Timestamp;
use serde_json::{Value, json};

const BODY: &str = "Porto Masters\nRegistration opens today\nhttps://reg.test/porto-masters";
/// What a change says after its date.
const FIRST: &str = "Venue: Hall A → Hall B";

#[test]
#[ignore = "the window the other tests start"]
fn the_page() {
    serve("selecting::the_page", |_, _| Selecting::default());
}

#[derive(Default)]
struct Selecting {
    /// How often the tile the last text lies on was clicked.
    clicks: usize,
    scroll: ScrollHandle,
}

impl Inspect for Selecting {
    fn inspect(&self, _: &Window, _: &App) -> Value {
        json!({"clicks": self.clicks})
    }
}

fn history() -> Vec<(Timestamp, FieldChange)> {
    let at: Timestamp = "2026-10-04T10:00:00Z".parse().expect("a moment");
    let change = |field: &str, old: &str, new: &str| FieldChange {
        field: field.to_owned(),
        old: old.to_owned(),
        new: new.to_owned(),
    };
    let long = "Palacio de Exposiciones y Congresos de la Ciudad, Edificio Principal, Avenida de la Marina 12, Vigo, Pontevedra, Spain";
    vec![
        (at, change("venue", "Hall A", "Hall B")),
        (at, change("venue", "Hall B", long)),
    ]
}

impl Render for Selecting {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let history = history_panel("history", &history(), cx);
        let body = panel(cx).child(SelectableText::new("body", BODY));
        let lying = div()
            .p_2()
            .child(SelectableText::new("lying", "Vigo, Spain"));
        let tile = Tile::new("tile", lying).on_click(cx.listener(|page, _, _, cx| {
            page.clicks += 1;
            cx.notify();
        }));
        let parts = vec![
            specimens("Changes", cx).child(card(cx).child(history)),
            specimens("Several lines", cx).child(body),
            specimens("On a tile", cx).child(div().w(px(240.0)).child(tile)),
        ];
        page(&self.scroll, parts)
    }
}

fn open() -> Harness {
    Harness::page("selecting::the_page")
}

fn place(app: &Harness, name: &str) -> Place {
    app.state().whole(name).expect("drawn")
}

/// Copies what is selected and waits until that is what `copied` says.
fn copies(app: &Harness, what: &str, copied: impl Fn(&str) -> bool) {
    app.set_clipboard("");
    app.shortcut("ctrl-c");
    app.wait_for(what, |state| state.clipboard().is_some_and(&copied));
}

/// Nothing could be dragged over: a change could be read, and typed again by hand.
#[test]
fn regression_a_change_in_the_history_is_selected_by_a_drag_and_copied() {
    let app = open();
    let line = place(&app, "history-0");
    let middle = line.centre().1;
    let end = (line.left + line.width - 2.0, middle);
    app.drag(end, (line.left + 1.0, middle));
    copies(&app, "the whole line", |text| {
        text.ends_with(FIRST) && text.contains("2026")
    });
    // From half way: the end of it, wherever exactly.
    let from = (line.left + 150.0, middle);
    app.drag(from, (line.left + 900.0, middle + 200.0));
    copies(&app, "the end of the line", |text| {
        text.len() < 60
            && !text.contains("2026")
            && FIRST.ends_with(text)
            && text.ends_with("Hall B")
    });
    app.close();
}

#[test]
fn rendered_selected_text_looks_right_over_several_lines() {
    let app = open();
    let body = place(&app, "body");
    let tall = body.height / 3.0;
    app.drag(
        (body.left + 40.0, body.top + tall / 2.0),
        (body.left + 120.0, body.top + tall * 2.5),
    );
    copies(&app, "from the first line into the last", |text| {
        text.contains("\nRegistration opens today\nhttps") && !text.starts_with("Porto")
    });
    assert_every_look(&app, "selected");
    app.close();
}

/// A long line goes on under itself, and is found there.
#[test]
fn rendered_a_change_of_two_lines_is_whole_and_selected_across_them() {
    let app = open();
    app.resize(760.0, 820.0);
    let select = |app: &Harness| {
        let (short, long) = (place(app, "history-0"), place(app, "history-1"));
        assert!(long.height > short.height * 1.5, "{long:?}");
        app.drag(
            (long.left + 1.0, long.top + short.height / 2.0),
            (long.left + long.width, long.top + long.height + 30.0),
        );
    };
    select(&app);
    copies(&app, "both lines", |text| {
        text.contains("2026") && text.ends_with("Spain")
    });
    // In another language it is another text, with nothing selected.
    assert_every_look_once(&app, "selected_lines", select);
    app.close();
}

#[test]
fn rendered_clicks_and_keys_select_as_in_any_text() {
    let app = open();
    let line = place(&app, "lying");
    app.double_click((line.left + 4.0, line.centre().1));
    copies(&app, "the word", |text| text == "Vigo");
    app.shortcut("shift-end");
    copies(&app, "up to the end", |text| text == "Vigo, Spain");
    app.shortcut("shift-left");
    copies(&app, "a letter less", |text| text == "Vigo, Spai");
    app.click("body");
    app.shortcut("ctrl-a");
    copies(&app, "everything", |text| text == BODY);
    let state = app.state();
    assert_eq!(state.page()["clicks"], 0, "selecting clicks nothing");
    app.close();
}

#[test]
fn rendered_a_click_elsewhere_lets_go_of_the_selection() {
    let app = open();
    let line = place(&app, "lying");
    app.double_click((line.left + 4.0, line.centre().1));
    copies(&app, "the word", |text| text == "Vigo");
    app.click_at((1100.0, 780.0));
    app.set_clipboard("untouched");
    app.shortcut("ctrl-c");
    // A shortcut is answered once it was handled.
    assert_eq!(app.state().clipboard(), Some("untouched"));
    app.close();
}

/// Only a click gave a text the keyboard: what could be copied with the mouse couldn't be without it.
#[test]
fn regression_rendered_tab_reaches_a_text_with_the_ring_and_selects_nothing() {
    let app = open();
    app.shortcut("tab");
    app.set_clipboard("untouched");
    app.shortcut("ctrl-c");
    assert_eq!(app.state().clipboard(), Some("untouched"));
    assert_every_look(&app, "ringed");
    app.shortcut("tab");
    app.shortcut("tab");
    app.shortcut("ctrl-a");
    copies(&app, "the third text, whole", |text| text == BODY);
    app.close();
}
