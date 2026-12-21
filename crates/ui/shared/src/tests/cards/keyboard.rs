/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 17:21:37.096916
+ Revised: 	2026/12/20 17:50:21.231299
*/

//! Who gets the keyboard when TCG+'s questions arrive: the answer field, as soon as it is seen, and never from under
//! someone who is typing elsewhere meanwhile.

use super::{
    asked::{ask, comment},
    made_up::World,
    shown::{alone, has_part, press_part},
    tab::StoreCards,
};
use crate::{
    fields::{InputEvent, TextField, TextInput, finish_editing},
    style::column,
    tests::until,
};
use bounty_board_core::stop::StopSignal;
use bounty_board_entries::Questionnaire;
use gpui::{
    AppContext, Context, Entity, IntoElement, ParentElement, Render, TestAppContext,
    VisualTestContext, Window, prelude::FluentBuilder,
};
use serde_json::{Value, json};
use std::rc::Rc;

/// Which tabs the window shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    Cards,
    Other,
    Both,
}

/// The cards and another tab's field, as the shell has them: what isn't open isn't drawn.
struct Tabs {
    open: Open,
    cards: Entity<StoreCards>,
    other: Entity<TextInput>,
    /// How often the other field was left.
    left: usize,
}

impl Tabs {
    fn new(world: &Rc<World>, open: Open, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let other = cx.new(|cx| TextInput::new("other", "", window, cx));
        cx.subscribe(&other, |tabs, _, event, _| {
            tabs.left += usize::from(*event == InputEvent::Left);
        })
        .detach();
        Self {
            open,
            cards: cx.new(|cx| StoreCards::new(world, window, cx)),
            other,
            left: 0,
        }
    }
}

impl Render for Tabs {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (cards, other) = (self.open != Open::Other, self.open != Open::Cards);
        column()
            .when(other, |tabs| tabs.child(TextField::new(&self.other)))
            .when(cards, |tabs| tabs.child(self.cards.clone()))
    }
}

struct Seen<'a> {
    tabs: Entity<Tabs>,
    go: StopSignal,
    cx: &'a mut VisualTestContext,
}

/// ran's chip of event 1 is clicked; TCG+ answers, with a question to write to, once told to.
fn clicked(open: Open, cx: &mut TestAppContext) -> Seen<'_> {
    let world = World::both();
    ask(&world, 1, Questionnaire::new(vec![comment()], ""));
    let go = world.hold();
    let world = Rc::new(world);
    let (tabs, cx) = alone(cx, |window, cx| Tabs::new(&world, open, window, cx));
    press_part("entry-1-1", cx);
    Seen { tabs, go, cx }
}

impl Seen<'_> {
    /// Opens another tab as the shell does, which finishes the field in use first.
    fn open(&mut self, open: Open) {
        self.cx.update(|_, cx| {
            finish_editing(cx);
            self.tabs.update(cx, |tabs, cx| {
                tabs.open = open;
                cx.notify();
            });
        });
        self.cx.run_until_parked();
    }

    fn type_text(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    /// TCG+'s questions arrive.
    fn answer(&mut self) {
        self.go.set();
        let tabs = self.tabs.clone();
        until(self.cx, "the questions", move |cx| {
            cx.read(|cx| tabs.read(cx).cards.read(cx).entry(1, cx)["asks"] == "ran")
        });
    }

    /// What the other field holds, and how often it was left.
    fn other(&self) -> (String, usize) {
        self.tabs.read_with(self.cx, |tabs, cx| {
            (tabs.other.read(cx).text().to_owned(), tabs.left)
        })
    }

    fn answers(&self) -> Value {
        let read = |tabs: &Tabs, cx: &gpui::App| tabs.cards.read(cx).entry(1, cx)["values"].clone();
        self.tabs.read_with(self.cx, read)
    }
}

/// The field nobody saw took the keyboard: what was being typed in the tab shown was left half typed, and the rest lost.
#[gpui::test]
fn regression_questions_for_a_hidden_tab_leave_the_keyboard_where_it_is(cx: &mut TestAppContext) {
    let mut seen = clicked(Open::Cards, cx);
    seen.open(Open::Other);
    press_part("other", seen.cx);
    seen.type_text("An");
    seen.answer();
    seen.type_text("a");
    assert_eq!(seen.other(), ("Ana".to_owned(), 0));
    seen.open(Open::Cards);
    assert!(has_part("entry-1-answer", seen.cx));
    seen.type_text("Hi");
    assert_eq!(seen.answers(), json!(["Hi"]), "its turn, once it is seen");
    assert_eq!(seen.other(), ("Ana".to_owned(), 1));
}

/// The same with both in sight: a search typed while TCG+ is asked goes on.
#[gpui::test]
fn regression_questions_never_take_the_keyboard_from_a_field_being_typed_in(
    cx: &mut TestAppContext,
) {
    let mut seen = clicked(Open::Both, cx);
    press_part("other", seen.cx);
    seen.type_text("An");
    seen.answer();
    seen.type_text("a");
    assert_eq!(seen.other(), ("Ana".to_owned(), 0));
    press_part("entry-1-answer", seen.cx);
    seen.type_text("Hi");
    assert_eq!(seen.answers(), json!(["Hi"]));
    assert_eq!(seen.other(), ("Ana".to_owned(), 1));
}

/// Nobody types: the answer can be written at once.
#[gpui::test]
fn unit_questions_in_sight_take_the_free_keyboard(cx: &mut TestAppContext) {
    let mut seen = clicked(Open::Both, cx);
    seen.answer();
    seen.type_text("Hi");
    assert_eq!(seen.answers(), json!(["Hi"]));
    assert_eq!(seen.other(), (String::new(), 0));
}
