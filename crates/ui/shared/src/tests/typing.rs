/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:14.872040
+ Revised: 	2026/12/21 09:00:32.064680
*/

//! A field in use, where no window of Windows' own is needed: an input method's composition, and that what was typed
//! is saved when the window is hidden, quits or goes behind another.

use super::window;
use crate::fields::{InputEvent, Outcome, SavingField, TextInput, finish_editing};
use gpui::{
    AppContext, Context, Entity, EntityInputHandler, IntoElement, ParentElement, Render,
    TestAppContext, VisualTestContext, Window, div,
};
use std::{cell::RefCell, rc::Rc};

type Saved = Rc<RefCell<Vec<String>>>;

struct Form(Entity<SavingField>);

impl Render for Form {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().child(self.0.read(cx).field())
    }
}

/// A window with one field, in use, and what it saves.
fn in_use(cx: &mut TestAppContext) -> (Entity<TextInput>, Saved, &mut VisualTestContext) {
    bounty_board_i18n::choose("en");
    let saved = Saved::default();
    let keep = Rc::clone(&saved);
    let (form, cx) = cx.add_window_view(|window, cx| {
        let save = move |typed: &str, _: &mut gpui::App| {
            keep.borrow_mut().push(typed.to_owned());
            Outcome::Saved
        };
        Form(cx.new(|cx| SavingField::with_value(("name", ""), save, window, cx)))
    });
    let input = form.read_with(cx, |form, cx| form.0.read(cx).input().clone());
    cx.update(|window, cx| window.focus(&input.read(cx).focus_handle()));
    cx.run_until_parked();
    (input, saved, cx)
}

fn text(input: &Entity<TextInput>, cx: &VisualTestContext) -> String {
    input.read_with(cx, |input, _| input.text().to_owned())
}

#[gpui::test]
fn unit_finishing_saves_the_field_in_use_once(cx: &mut TestAppContext) {
    let (input, saved, cx) = in_use(cx);
    cx.simulate_input("Vigo");
    assert_eq!(text(&input, cx), "Vigo");
    assert!(saved.borrow().is_empty(), "not while it is typed");
    cx.update(|_, cx| finish_editing(cx));
    cx.run_until_parked();
    cx.update(|_, cx| finish_editing(cx));
    cx.run_until_parked();
    assert_eq!(*saved.borrow(), ["Vigo"]);
}

/// The window may be closed from the taskbar while another is in use: nothing would say the field was left.
#[gpui::test]
fn unit_a_field_is_saved_when_its_window_goes_behind(cx: &mut TestAppContext) {
    let (_, saved, cx) = in_use(cx);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx.simulate_input("Lugo");
    cx.deactivate_window();
    cx.run_until_parked();
    assert_eq!(*saved.borrow(), ["Lugo"]);
}

/// An input method shows each step of a composition in the text; only what it ends in stays, as one step to undo.
#[gpui::test]
fn unit_a_composition_replaces_itself_until_it_is_done(cx: &mut TestAppContext) {
    let (input, _, cx) = in_use(cx);
    cx.simulate_input("a");
    let compose = |text: &str, cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            input.update(cx, |input, cx| {
                let end = text.encode_utf16().count();
                input.replace_and_mark_text_in_range(None, text, Some(end..end), window, cx);
                (
                    input.marked_text_range(window, cx),
                    input
                        .selected_text_range(false, window, cx)
                        .map(|at| at.range),
                )
            })
        })
    };
    assert_eq!(compose("に", cx), (Some(1..2), Some(2..2)));
    assert_eq!(compose("にほ", cx), (Some(1..3), Some(3..3)));
    assert_eq!(text(&input, cx), "aにほ");
    cx.update(|window, cx| {
        input.update(cx, |input, cx| {
            input.replace_text_in_range(None, "日本", window, cx);
            assert_eq!(input.marked_text_range(window, cx), None);
        });
    });
    assert_eq!(text(&input, cx), "a日本");
    cx.simulate_keystrokes("ctrl-z");
    assert_eq!(text(&input, cx), "a");
}

/// What Windows asks of a secret is answered with its bullets.
#[gpui::test]
fn unit_a_secret_is_told_to_the_system_as_bullets(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let input =
        cx.update(|window, cx| cx.new(|cx| TextInput::new("secret", "abc", window, cx).masked()));
    let told = cx.update(|window, cx| {
        input.update(cx, |input, cx| {
            input.text_for_range(0..10, &mut None, window, cx)
        })
    });
    assert_eq!(told.as_deref(), Some("•••"));
}

/// Two fields, the first of which can be out of sight: a list doesn't draw the cards scrolled away.
struct Cards {
    fields: [Entity<SavingField>; 2],
    first_drawn: usize,
}

impl Render for Cards {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let drawn = self.fields[self.first_drawn..].iter();
        div().children(
            drawn
                .map(|field| field.read(cx).field())
                .collect::<Vec<_>>(),
        )
    }
}

/// A field scrolled out of sight never noticed that it was left, and what was typed in it was lost.
#[gpui::test]
fn regression_a_field_out_of_sight_is_saved_when_another_is_used(cx: &mut TestAppContext) {
    bounty_board_i18n::choose("en");
    let saved = Saved::default();
    let (cards, cx) = cx.add_window_view(|window, cx| {
        let fields = ["first", "second"].map(|name| {
            let keep = Rc::clone(&saved);
            let save = move |typed: &str, _: &mut gpui::App| {
                keep.borrow_mut().push(format!("{name}={typed}"));
                Outcome::Saved
            };
            cx.new(|cx| SavingField::with_value((name, ""), save, window, cx))
        });
        Cards {
            fields,
            first_drawn: 0,
        }
    });
    let type_in = |place: usize, text: &str, cx: &mut VisualTestContext| {
        let field = cards.read_with(cx, |cards, _| cards.fields[place].clone());
        let input = field.read_with(cx, |field, _| field.input().clone());
        cx.update(|window, cx| window.focus(&input.read(cx).focus_handle()));
        cx.run_until_parked();
        cx.simulate_input(text);
    };
    type_in(0, "typed", cx);
    cards.update(cx, |cards, cx| {
        cards.first_drawn = 1;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(saved.borrow().is_empty(), "nobody noticed yet");
    type_in(1, "more", cx);
    assert_eq!(*saved.borrow(), ["first=typed"]);
    cx.update(|_, cx| finish_editing(cx));
    assert_eq!(*saved.borrow(), ["first=typed", "second=more"]);
}

/// A field that shows a value to copy, not to change.
struct Shown(Entity<TextInput>);

impl Render for Shown {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(crate::fields::TextField::new(&self.0))
    }
}

#[gpui::test]
fn unit_a_read_only_field_keeps_its_text_and_says_no_change(cx: &mut TestAppContext) {
    bounty_board_i18n::choose("en");
    let heard: Rc<RefCell<Vec<String>>> = Rc::default();
    let (shown, cx) = cx.add_window_view(|window, cx| {
        let input = cx.new(|cx| TextInput::new("shown", "Lugo", window, cx).read_only());
        let keep = Rc::clone(&heard);
        cx.subscribe(&input, move |_, _, event: &InputEvent, _| {
            keep.borrow_mut().push(format!("{event:?}"));
        })
        .detach();
        Shown(input)
    });
    let input = shown.read_with(cx, |shown, _| shown.0.clone());
    assert!(input.read_with(cx, |input, _| input.is_read_only()));
    cx.update(|window, cx| window.focus(&input.read(cx).focus_handle()));
    cx.run_until_parked();
    cx.simulate_input("Vigo");
    cx.simulate_keystrokes("backspace ctrl-a delete");
    cx.update(|window, cx| {
        input.update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(None, "に", Some(1..1), window, cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(text(&input, cx), "Lugo");
    assert!(
        !heard.borrow().iter().any(|event| event == "Changed"),
        "{heard:?}"
    );
}
