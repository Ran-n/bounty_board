/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:12:48.230761
+ Revised: 	2026/12/20 13:58:34.417074
*/

//! The made-up tabs: each counts how often it was read and drawn, keeps the keys it took, and asks the window for
//! whatever its buttons say. Settings has a field that saves itself, as the real one does.

use crate::{AnyTab, tab};
use bounty_board_settings::{Settings, SettingsRepository, ViewState, testing::FakeSettings};
use bounty_board_ui_shared::{
    Located,
    controls::Button,
    driver::Inspect,
    fields::{Outcome, SavingField, TextInput},
    settings,
    style::{column, row},
    tab::{MapTarget, Request, Tab, TabId, Taken},
};
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, IntoElement, Keystroke, ParentElement, Render,
    Styled, Window, div,
};
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc, sync::Arc};

/// What a made-up tab did.
#[derive(Default)]
pub struct Seen {
    pub refreshed: usize,
    pub drawn: usize,
    pub keys: String,
    pub made: usize,
}

pub type Diary = Rc<RefCell<Seen>>;

pub struct MadeUp {
    id: TabId,
    seen: Diary,
    /// The mail server's name; Settings alone has it.
    field: Option<Entity<SavingField>>,
}

impl MadeUp {
    /// The text of its field.
    pub fn input(&self, cx: &App) -> Entity<TextInput> {
        let field = self.field.as_ref().expect("the tab with a field");
        field.read(cx).input().clone()
    }
}

/// A field that saves the mail server's name once it is left.
fn mail_server(
    settings: &Arc<FakeSettings>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<SavingField> {
    let host = settings.current().email.smtp_host.clone();
    let settings = Arc::clone(settings);
    let save = move |typed: &str, _: &mut App| {
        let change = |all: &mut Settings| typed.clone_into(&mut all.email.smtp_host);
        Outcome::of(settings::update(&*settings, change))
    };
    cx.new(|cx| SavingField::with_value(("mail-server", &host), save, window, cx))
}

/// The requests a made-up tab has a button for.
fn requests() -> [(&'static str, Request); 6] {
    let tournament = |located| MapTarget::Tournament {
        id: 7,
        located,
        address: "Porto, Portugal".to_owned(),
    };
    let store = MapTarget::Store {
        id: 9,
        located: false,
        address: "Rúa do Príncipe 1, Vigo".to_owned(),
    };
    [
        ("ask-map", Request::ShowOnMap(tournament(true))),
        ("ask-map-unknown", Request::ShowOnMap(tournament(false))),
        ("ask-map-store", Request::ShowOnMap(store)),
        ("ask-home", Request::PickHomeOnMap),
        ("ask-updates", Request::OpenUpdates),
        ("ask-check", Request::CheckNow),
    ]
}

impl Render for MadeUp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut seen = self.seen.borrow_mut();
        seen.drawn += 1;
        let buttons = requests().map(|(name, asked)| {
            let ask = cx.listener(move |_, _, _, cx| cx.emit(asked.clone()));
            Button::new(name, name).on_click(ask)
        });
        let told = format!("{} read {} times", self.id.key(), seen.refreshed);
        column()
            .gap_2()
            .child(div().child(told).located("told"))
            .child(row().flex_wrap().gap_2().children(buttons))
            .children(self.field.as_ref().map(|field| field.read(cx).field()))
    }
}

impl EventEmitter<Request> for MadeUp {}

impl Tab for MadeUp {
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.seen.borrow_mut().refreshed += 1;
        cx.notify();
    }

    fn refreshes_itself(&self) -> bool {
        !matches!(self.id, TabId::Players | TabId::Settings)
    }

    /// The keys typed are its filter.
    fn save_into(&self, view: &mut ViewState) {
        let keys = self.seen.borrow().keys.clone();
        match self.id {
            TabId::Regionals => view.regionals.query = keys,
            TabId::Events => view.events.query = keys,
            _ => {}
        }
    }

    /// Tournaments, All events and Products take keys; the others don't.
    fn on_key(&mut self, key: &Keystroke, cx: &mut Context<Self>) -> Taken {
        if !matches!(self.id, TabId::Regionals | TabId::Events | TabId::Products) {
            return Taken::No;
        }
        self.seen.borrow_mut().keys.push_str(&key.key);
        cx.notify();
        Taken::Yes
    }
}

impl Inspect for MadeUp {
    fn inspect(&self, window: &Window, cx: &App) -> Value {
        let seen = self.seen.borrow();
        let input = self.field.as_ref().map(|field| field.read(cx).input());
        let input = input.map(|input| input.read(cx));
        json!({
            "refreshed": seen.refreshed, "keys": seen.keys, "made": seen.made,
            "screens": crate::screens(cx).len(),
            "typed": input.map(TextInput::text),
            "typing": input.is_some_and(|input| input.is_focused(window)),
        })
    }
}

/// The tab `id`, which writes down what it does in `seen`.
pub fn made_up(
    (id, seen): (TabId, &Diary),
    settings: &Arc<FakeSettings>,
    window: &mut Window,
    cx: &mut App,
) -> Box<dyn AnyTab> {
    seen.borrow_mut().made += 1;
    let seen = Rc::clone(seen);
    let field = (id == TabId::Settings).then(|| mail_server(settings, window, cx));
    let view: Entity<MadeUp> = cx.new(|_| MadeUp { id, seen, field });
    tab(id, view)
}
