/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:15.443884
+ Revised: 	2026/12/21 12:30:09.355984
*/

//! Text fields in every state: the page, and how they look. What typing does is in `typing`.

use super::frame::{any, assert_every_look, page, specimens};
use bounty_board_i18n::t;
use bounty_board_ui_shared::{
    Icon,
    controls::{Choice, Dropdown},
    driver::{Inspect, serve},
    fields::{InputEvent, Outcome, SavingField, TextField, TextInput, search_field, whole_number},
    harness::App as Harness,
    style::row,
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Render,
    ScrollHandle, Styled, Window, div, px,
};
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};

#[test]
#[ignore = "the window the other tests start"]
fn the_page() {
    serve("fields::the_page", Fields::new);
}

/// What the saving fields saved, in order.
type SavedValues = Rc<RefCell<Vec<String>>>;

struct Fields {
    plain: Plain,
    saving: Saving,
    /// What the search said, in order.
    heard: Vec<String>,
    scroll: ScrollHandle,
}

struct Plain {
    name: Entity<TextInput>,
    empty: Entity<TextInput>,
    search: Entity<TextInput>,
    secret: Entity<TextInput>,
    off: Entity<TextInput>,
    radius: Entity<TextInput>,
    phone: Entity<TextInput>,
}

/// Fields that save themselves, and what they saved.
struct Saving {
    host: Entity<SavingField>,
    port: Entity<SavingField>,
    refused: Entity<SavingField>,
    saved: SavedValues,
}

impl Plain {
    fn new(window: &mut Window, cx: &mut App) -> Self {
        let mut input =
            |id: &'static str, text: &str| cx.new(|cx| TextInput::new(id, text, window, cx));
        let plain = Self {
            name: input("name", "Ana María 🎴 Pérez"),
            empty: input("empty", ""),
            search: input("search", "romance dawn"),
            off: input("off", "ana"),
            radius: input("radius", "60"),
            phone: input("phone", ""),
            secret: cx.new(|cx| TextInput::new("secret", "open sesame", window, cx).masked()),
        };
        plain
            .off
            .update(cx, |off, cx| off.set_availability(false, cx));
        plain
    }
}

impl Saving {
    fn new(window: &mut Window, cx: &mut App) -> Self {
        let saved = SavedValues::default();
        let saver = {
            let saved = Rc::clone(&saved);
            move |typed: &str| {
                saved.borrow_mut().push(typed.to_owned());
                Outcome::Saved
            }
        };
        let save = saver.clone();
        let save = move |typed: &str, _: &mut App| save(typed);
        let host = ("host", "mail.example.test");
        let host = cx.new(|cx| SavingField::with_value(host, save, window, cx));
        let save = whole_number(1, 65535, move |port, _| saver(&port.to_string()));
        let port = cx.new(|cx| SavingField::with_value(("port", "587"), save, window, cx));
        let refuse = |_: &str, _: &mut App| Outcome::Refused("failure.vault".into());
        let refused = cx.new(|cx| {
            let mut field = SavingField::with_value(("refused", ""), refuse, window, cx);
            field.fill("no@", cx);
            field
        });
        Self {
            host,
            port,
            refused,
            saved,
        }
    }
}

impl Fields {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let plain = Plain::new(window, cx);
        cx.subscribe(&plain.search, |page, _, event: &InputEvent, cx| {
            page.heard.push(format!("{event:?}"));
            cx.notify();
        })
        .detach();
        Self {
            plain,
            saving: Saving::new(window, cx),
            heard: Vec::new(),
            scroll: ScrollHandle::new(),
        }
    }

    fn plain(&self, cx: &Context<Self>) -> Div {
        specimens("Fields", cx)
            .child(side_by_side([
                any(TextField::new(&self.plain.name).label(t("players.full_name"))),
                any(TextField::new(&self.plain.empty)
                    .label(t("settings.home.field"))
                    .hint(t("settings.home.hint"))
                    .help(t("settings.home.not_set"))),
            ]))
            .child(side_by_side([
                any(search_field(&self.plain.search, t("stores.search"))),
                any(TextField::new(&self.plain.off).icon(Icon::Person)),
            ]))
            .child(side_by_side([
                any(TextField::new(&self.plain.secret).label(t("settings.channels.app_password"))),
                any(TextField::new(&self.plain.radius)
                    .label(t("settings.stores.search_within"))
                    .suffix("km")
                    .width(130.0)),
            ]))
    }

    fn saving(&self, cx: &Context<Self>) -> Div {
        let field =
            |field: &Entity<SavingField>, words: &str| any(field.read(cx).field().label(t(words)));
        let spain = Choice::new("ES", "+34").flag("ES");
        let country = Dropdown::new("phone-country", vec![spain], "ES");
        let phone = TextField::new(&self.plain.phone)
            .label(t("players.full_phone"))
            .hint(t("players.hint.phone"));
        let phone = row().items_end().gap_2().child(country).child(phone);
        specimens("Fields that save themselves", cx)
            .child(side_by_side([
                field(&self.saving.host, "settings.channels.smtp_host"),
                field(&self.saving.port, "settings.channels.port"),
            ]))
            .child(side_by_side([
                field(&self.saving.refused, "settings.channels.from"),
                any(phone),
            ]))
    }
}

fn side_by_side(fields: [AnyElement; 2]) -> Div {
    let fields = fields.map(|field| div().flex_1().min_w_0().child(field));
    row().items_start().gap(px(16.0)).children(fields)
}

impl Inspect for Fields {
    fn inspect(&self, window: &Window, cx: &App) -> Value {
        let saving = |field: &Entity<SavingField>| {
            let field = field.read(cx);
            let input = field.input().read(cx);
            let (text, selected) = (input.text().to_owned(), input.selected().to_owned());
            json!({"text": text, "selected": selected, "error": field.error(), "saved": field.just_saved()})
        };
        let inputs = [
            &self.plain.name,
            &self.plain.empty,
            &self.plain.search,
            &self.plain.secret,
            &self.plain.off,
            &self.plain.phone,
            self.saving.host.read(cx).input(),
            self.saving.port.read(cx).input(),
        ];
        let focused = inputs
            .iter()
            .position(|input| input.read(cx).is_focused(window));
        json!({
            "name": self.plain.name.read(cx).text(), "name_selected": self.plain.name.read(cx).selected(), "empty": self.plain.empty.read(cx).text(),
            "search": self.plain.search.read(cx).text(), "secret": self.plain.secret.read(cx).text(),
            "secret_shown": self.plain.secret.read(cx).shown(), "off": self.plain.off.read(cx).text(),
            "focused": focused, "host": saving(&self.saving.host), "port": saving(&self.saving.port),
            "refused": saving(&self.saving.refused), "saved": *self.saving.saved.borrow(), "heard": self.heard,
        })
    }
}

impl Render for Fields {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let parts = vec![self.plain(cx), self.saving(cx)];
        page(&self.scroll, parts)
    }
}

pub fn open() -> Harness {
    Harness::page("fields::the_page")
}

#[test]
fn rendered_fields_in_every_state() {
    let app = open();
    assert_every_look(&app, "fields");
    app.close();
}
