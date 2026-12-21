/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:14.591424
+ Revised: 	2026/12/20 17:14:08.519911
*/

//! The ported cases of `tests/ui/test_ui_fixes.py` and `test_remembered_open_state.py` about fields that save
//! themselves when they are left.

use super::{REFUSED, locked, window};
use crate::{
    fields::{Outcome, SavingField, TextInput, Wording, finish_editing, whole_number},
    settings,
};
use bounty_board_core::log_capture::logs_at;
use bounty_board_settings::{Settings, SettingsRepository, testing::FakeSettings};
use gpui::{App, AppContext, Entity, TestAppContext, VisualTestContext};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};
use tracing::Level;

/// A saver of the mail server's name, as Settings makes it.
fn saver(settings: &Arc<FakeSettings>) -> impl Fn(&str, &mut App) -> Outcome + use<> {
    let settings = Arc::clone(settings);
    move |typed, _| {
        let change = |all: &mut Settings| typed.clone_into(&mut all.email.smtp_host);
        Outcome::of(settings::update(&*settings, change))
    }
}

/// A field holding `value`.
fn field(
    value: &str,
    save: impl Fn(&str, &mut App) -> Outcome + 'static,
    cx: &mut VisualTestContext,
) -> Entity<SavingField> {
    cx.update(|window, cx| cx.new(|cx| SavingField::with_value(("host", value), save, window, cx)))
}

/// Put `text` in the field as typing would, and leave it.
fn typed(field: &Entity<SavingField>, text: &str, cx: &mut VisualTestContext) {
    field.update(cx, |field, cx| field.fill(text, cx));
}

fn error(field: &Entity<SavingField>, cx: &VisualTestContext) -> Option<String> {
    field.read_with(cx, |field, _| field.error())
}

fn just_saved(field: &Entity<SavingField>, cx: &VisualTestContext) -> bool {
    field.read_with(cx, |field, _| field.just_saved())
}

/// A refused write left the handler with nobody told that the value was not kept.
#[gpui::test]
fn regression_a_text_setting_that_cannot_be_saved_shows_why_and_is_not_marked_saved(
    cx: &mut TestAppContext,
) {
    let (_, cx) = window(cx);
    let field = field("old", saver(&locked()), cx);
    let ((), log) = logs_at(Level::ERROR, || typed(&field, "new", cx));
    assert!(error(&field, cx).is_some_and(|why| why.starts_with(REFUSED)));
    assert!(!just_saved(&field, cx));
    assert!(log.contains("could not save the settings"), "{log}");
    // Still unsaved: tried again when it is left again, not skipped as "unchanged".
    let ((), log) = logs_at(Level::ERROR, || {
        field.update(cx, |field, cx| field.commit(cx));
    });
    assert!(log.contains("could not save the settings"), "{log}");
}

#[gpui::test]
fn regression_a_number_setting_that_cannot_be_saved_shows_why(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let settings = locked();
    let save = whole_number(1, 65535, move |_, _| {
        Outcome::of(settings::update(&*settings, |_| ()))
    });
    let field = field("25", save, cx);
    typed(&field, "587", cx);
    assert!(error(&field, cx).is_some_and(|why| why.starts_with(REFUSED)));
}

#[gpui::test]
fn unit_a_number_out_of_range_is_refused_with_the_range(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let field = field("25", whole_number(1, 65535, |_, _| Outcome::Saved), cx);
    let words = "Enter a whole number from 1 to 65535";
    for wrong in ["0", "65536", "", "ten"] {
        typed(&field, wrong, cx);
        assert_eq!(error(&field, cx).as_deref(), Some(words), "{wrong:?}");
    }
    typed(&field, "587", cx);
    assert!(just_saved(&field, cx));
}

#[gpui::test]
fn test_saving_works_as_before_when_the_write_succeeds(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let settings = Arc::new(FakeSettings::default());
    let field = field("old", saver(&settings), cx);
    typed(&field, "mail.test", cx);
    assert_eq!(error(&field, cx), None);
    assert_eq!(settings.current().email.smtp_host, "mail.test");
    assert!(just_saved(&field, cx));
}

/// Leaving a field whose text was put back to the saved one left the old error showing.
#[gpui::test]
fn regression_a_rejected_edit_put_back_to_the_saved_value_loses_its_error(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let save = |typed: &str, _: &mut App| {
        if typed.contains('!') {
            Outcome::Refused(Wording::new(|| "no".to_owned()))
        } else {
            Outcome::Saved
        }
    };
    let field = field("smtp.example.test", save, cx);
    typed(&field, "smtp!", cx);
    assert_eq!(error(&field, cx).as_deref(), Some("no"));
    typed(&field, "smtp.example.test", cx);
    assert_eq!(error(&field, cx), None);
}

#[gpui::test]
fn unit_a_slow_save_is_told_when_it_ends_and_not_started_twice(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let saves = Rc::new(Cell::new(0));
    let counted = Rc::clone(&saves);
    let save = move |_: &str, _: &mut App| {
        counted.set(counted.get() + 1);
        Outcome::UnderWay
    };
    let field = field("", save, cx);
    let settle = |outcome, cx: &mut VisualTestContext| {
        field.update(cx, |field, cx| field.settle(outcome, cx));
    };
    typed(&field, "token", cx);
    typed(&field, "token", cx);
    assert_eq!((saves.get(), just_saved(&field, cx)), (1, false));
    settle(Outcome::Refused("failure.vault".into()), cx);
    assert!(error(&field, cx).is_some());
    typed(&field, "token", cx);
    settle(Outcome::Saved, cx);
    assert_eq!((saves.get(), error(&field, cx)), (2, None));
}

/// A field whose saves take a while, and what it was given to save.
fn slow(
    value: &str,
    cx: &mut VisualTestContext,
) -> (Entity<SavingField>, Rc<RefCell<Vec<String>>>) {
    let saves: Rc<RefCell<Vec<String>>> = Rc::default();
    let given = Rc::clone(&saves);
    let save = move |typed: &str, _: &mut App| {
        given.borrow_mut().push(typed.to_owned());
        Outcome::UnderWay
    };
    (field(value, save, cx), saves)
}

fn settle(field: &Entity<SavingField>, outcome: Outcome, cx: &mut VisualTestContext) {
    field.update(cx, |field, cx| field.settle(outcome, cx));
}

/// The answer to the first value was taken for the second's: a refused value then looked saved and was never tried
/// again.
#[gpui::test]
fn regression_an_answer_is_never_credited_to_a_newer_value(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let (field, saves) = slow("", cx);
    typed(&field, "first", cx);
    typed(&field, "second", cx);
    assert_eq!(*saves.borrow(), ["first"], "one at a time");
    settle(&field, Outcome::Saved, cx);
    assert!(!just_saved(&field, cx), "the second isn't saved yet");
    assert_eq!(*saves.borrow(), ["first", "second"]);
    settle(&field, Outcome::Refused("failure.vault".into()), cx);
    assert!(error(&field, cx).is_some());
    field.update(cx, |field, cx| field.commit(cx));
    assert_eq!(
        *saves.borrow(),
        ["first", "second", "second"],
        "tried again"
    );
    settle(&field, Outcome::Saved, cx);
    assert!(just_saved(&field, cx) && error(&field, cx).is_none());
}

/// The screen showed the old value as saved while the store held the new one.
#[gpui::test]
fn regression_the_old_value_put_back_during_a_save_is_saved_after_it(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let (field, saves) = slow("old", cx);
    typed(&field, "new", cx);
    typed(&field, "old", cx);
    settle(&field, Outcome::Saved, cx);
    assert!(!just_saved(&field, cx));
    assert_eq!(*saves.borrow(), ["new", "old"]);
    settle(&field, Outcome::Saved, cx);
    assert!(just_saved(&field, cx));
    // Refused, the old value is still the saved one: nothing to do, and nothing wrong.
    typed(&field, "new", cx);
    typed(&field, "old", cx);
    settle(&field, Outcome::Refused("failure.vault".into()), cx);
    assert_eq!((saves.borrow().len(), error(&field, cx)), (3, None));
}

/// A country that could not be stored stayed in its box, its flag beside another that had gone back.
#[gpui::test]
fn regression_a_picked_value_that_is_not_saved_goes_back_to_the_saved_one(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let (field, saves) = slow("Spain", cx);
    let put_back = |cx: &mut VisualTestContext| {
        field.update(cx, |field, cx| field.put_back("failure.vault".into(), cx));
        field.read_with(cx, |field, cx| field.input().read(cx).text().to_owned())
    };
    typed(&field, "Portugal", cx);
    assert_eq!(put_back(cx), "Spain");
    assert!(error(&field, cx).is_some(), "and why stays");
    typed(&field, "Portugal", cx);
    assert_eq!(saves.borrow().len(), 2, "it can be picked again");
    typed(&field, "France", cx);
    assert_eq!(put_back(cx), "France", "picked since, and saved next");
    assert_eq!(error(&field, cx), None);
    settle(&field, Outcome::Saved, cx);
    assert!(just_saved(&field, cx));
    typed(&field, "Portugal", cx);
    assert_eq!(put_back(cx), "France");
    typed(&field, "France", cx);
    assert_eq!(error(&field, cx), None, "picking the saved one mends it");
    let expected = ["Portugal", "Portugal", "France", "Portugal"];
    assert_eq!(*saves.borrow(), expected);
}

/// While the next value is being typed, the answer to the last says nothing about it, and nothing is saved yet.
#[gpui::test]
fn unit_an_answer_during_typing_is_not_told_of_what_is_typed(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let (field, saves) = slow("", cx);
    let input = field.read_with(cx, |field, _| field.input().clone());
    let refused = Outcome::Refused("failure.vault".into());
    for (more, outcome) in [("x", Outcome::Saved), ("z", refused)] {
        typed(&field, "whole", cx);
        input.update(cx, |input, cx| input.edit(cx, |line| line.insert(more)));
        settle(&field, outcome, cx);
        assert!(!just_saved(&field, cx) && error(&field, cx).is_none());
        field.update(cx, |field, cx| field.commit(cx));
        settle(&field, Outcome::Saved, cx);
        assert!(just_saved(&field, cx));
    }
    assert_eq!(*saves.borrow(), ["whole", "wholex", "whole", "wholez"]);
    input.update(cx, |input, cx| input.edit(cx, |line| line.insert("y")));
    cx.run_until_parked();
    assert!(
        !just_saved(&field, cx),
        "the words leave with the next letter"
    );
}

#[gpui::test]
fn unit_an_answer_nobody_waits_for_is_logged_and_changes_nothing(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let (field, _) = slow("old", cx);
    let ((), log) = logs_at(Level::ERROR, || settle(&field, Outcome::Saved, cx));
    assert!(log.contains("no field waits for"), "{log}");
    assert!(!just_saved(&field, cx));
}

#[gpui::test]
fn unit_a_setting_changed_elsewhere_shows_unless_it_is_being_typed_over(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let field = field("old", |_, _| Outcome::Saved, cx);
    let input = field.read_with(cx, |field, _| field.input().clone());
    let text = |cx: &VisualTestContext| input.read_with(cx, |input, _| input.text().to_owned());
    field.update(cx, |field, cx| field.saved_elsewhere("new", cx));
    assert_eq!(text(cx), "new");
    input.update(cx, |input, cx| input.set_text("typing", cx));
    field.update(cx, |field, cx| field.saved_elsewhere("newer", cx));
    assert_eq!(text(cx), "typing");
}

#[gpui::test]
fn unit_finishing_with_no_field_in_use_does_nothing(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let input = cx.update(|window, cx| cx.new(|cx| TextInput::new("a", "b", window, cx)));
    cx.update(|_, cx| finish_editing(cx));
    input.read_with(cx, |input, _| assert_eq!(input.text(), "b"));
}
