/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 08:33:31.474718
+ Revised: 	2026/12/21 09:00:32.259035
*/

//! What the tabs asked of the controls since the first pages: a chip's hint, a small face for a dropdown, a field's
//! slot after its text and a field to read only, the stand-ins in the middle of their room, and a failure told
//! without being logged.

use super::frame::{any, assert_every_look, line, page, specimens};
use bounty_board_i18n::{t, t_with};
use bounty_board_ui_shared::{
    Icon,
    controls::{Button, Chip, Choice, Dropdown, IconButton, empty_state, loading_state},
    driver::{Inspect, serve},
    fields::{TextField, TextInput},
    harness::App as Harness,
    messages,
    style::row,
};
use gpui::{
    App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Render, ScrollHandle,
    Styled, Window, div, px,
};
use serde_json::{Value, json};

const SHOWN: &str = "https://example.test/calendar.ics";

#[test]
#[ignore = "the window the other tests start"]
fn the_page() {
    serve("additions::the_page", |window, cx| Additions {
        shown: cx.new(|cx| TextInput::new("shown", SHOWN, window, cx).read_only()),
        typed: cx.new(|cx| TextInput::new("typed", "60", window, cx)),
        scroll: ScrollHandle::new(),
    });
}

struct Additions {
    shown: Entity<TextInput>,
    typed: Entity<TextInput>,
    scroll: ScrollHandle,
}

impl Additions {
    fn small(cx: &Context<Self>) -> Div {
        let hinted = Chip::new("hinted-chip", t("filter.show_past")).tooltip(t("card.going_tip"));
        let choices = || {
            vec![
                Choice::new("ES", "+34").flag("ES"),
                Choice::new("PT", "+351"),
            ]
        };
        let full = Dropdown::new("full-face", choices(), "ES");
        let compact = Dropdown::new("compact-face", choices(), "PT").compact();
        let off = Dropdown::new("compact-off", choices(), "ES")
            .compact()
            .enabled(false);
        let chip = Chip::new("beside", t("filter.favourites_only"));
        specimens(
            "A chip's hint, and the small face of a dropdown beside a chip",
            cx,
        )
        .child(line([
            any(hinted),
            any(full),
            any(compact),
            any(off),
            any(chip),
        ]))
    }

    fn fields(&self, cx: &Context<Self>) -> Div {
        let what: [(&str, &dyn std::fmt::Display); 1] = [("what_lower", &"link")];
        let copy = IconButton::new(
            "copy-shown",
            Icon::ContentCopy,
            t_with("common.copy_what", &what),
        );
        let shown = TextField::new(&self.shown)
            .label(t("field.link"))
            .after(copy);
        let typed = TextField::new(&self.typed)
            .label(t("settings.stores.search_within"))
            .suffix("km")
            .after(div().child(t("common.loading")))
            .width(260.0);
        let fields = [any(shown), any(typed)].map(|field| div().flex_1().min_w_0().child(field));
        specimens(
            "A field to read only, and what comes after a field's text",
            cx,
        )
        .child(row().items_start().gap(px(16.0)).children(fields))
    }

    fn stand_ins(cx: &Context<Self>) -> Div {
        let room = |inside: Div| any(div().flex().h(px(220.0)).flex_1().min_w_0().child(inside));
        let empty = room(empty_state(t("events.empty"), Icon::Search, cx));
        let loading = room(loading_state(cx));
        let fail =
            Button::new("say-failure", "Say a failure already logged").on_click(|_, _, cx| {
                messages::failure(t("settings.locked"), cx);
            });
        specimens("What stands in for nothing, in the middle of its room", cx)
            .child(row().gap(px(16.0)).children([empty, loading]))
            .child(line([any(fail)]))
    }
}

impl Inspect for Additions {
    fn inspect(&self, _: &Window, cx: &App) -> Value {
        json!({"shown": self.shown.read(cx).text(), "typed": self.typed.read(cx).text()})
    }
}

impl Render for Additions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let parts = vec![Self::small(cx), self.fields(cx), Self::stand_ins(cx)];
        page(&self.scroll, parts)
    }
}

fn open() -> Harness {
    Harness::page("additions::the_page")
}

#[test]
fn rendered_the_additions_in_every_state() {
    let app = open();
    assert_every_look(&app, "additions");
    app.close();
}

#[test]
fn rendered_a_chip_with_a_hint_says_it_under_the_pointer() {
    let app = open();
    app.hover("hinted-chip");
    app.wait_for("its hint", |state| {
        state.hints() == ["Mark who's going and copy players' details"]
    });
    app.close();
}

#[test]
fn rendered_a_failure_already_logged_is_shown_and_not_logged_again() {
    let app = open();
    app.click("say-failure");
    let state = app.wait_for("the failure", |state| state.messages().len() == 1);
    assert!(state.messages()[0].0, "a failure: {state:?}");
    let said = state.messages()[0].1.to_owned();
    assert!(!app.log().contains(&said), "{}", app.log());
    app.close();
}

#[test]
fn rendered_typing_in_a_read_only_field_changes_nothing() {
    let app = open();
    app.click("shown");
    app.type_text("more");
    app.press(bounty_board_ui_shared::harness::Key::Backspace);
    app.click("typed");
    app.type_text("5");
    let state = app.wait_for("the other field typed in", |state| {
        state.page()["typed"] == "605"
    });
    assert_eq!(state.page()["shown"], SHOWN);
    app.close();
}
