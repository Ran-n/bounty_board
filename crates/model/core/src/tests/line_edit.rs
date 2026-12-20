/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:55:03.357957
+ Revised: 	2026/12/20 01:55:03.357957
*/

//! A one-line text under edit.

use crate::line_edit::{BULLET, LineEdit, Mask, Reach, Selecting, Step};
use proptest::prelude::*;

fn plain(text: &str) -> LineEdit {
    LineEdit::new(text, Mask::Plain)
}

#[test]
fn unit_typing_goes_in_at_the_caret_and_over_the_selection() {
    let mut line = plain("Vigo");
    line.insert(", Spain");
    assert_eq!((line.text(), line.caret()), ("Vigo, Spain", 11));
    line.place(0, Selecting::Moves);
    line.place(4, Selecting::Extends);
    assert_eq!((line.selection(), line.is_reversed()), (0..4, false));
    line.insert("Lugo");
    assert_eq!((line.text(), line.caret()), ("Lugo, Spain", 4));
    assert!(line.selection().is_empty());
}

#[test]
fn unit_the_caret_steps_over_whole_graphemes() {
    let mut line = plain("a🏴‍☠️é");
    line.step(Step::Back(Reach::Grapheme), Selecting::Moves);
    line.step(Step::Back(Reach::Grapheme), Selecting::Moves);
    assert_eq!(line.caret(), 1);
    line.delete(Step::Forward(Reach::Grapheme));
    assert_eq!(line.text(), "aé");
    line.delete(Step::Back(Reach::Grapheme));
    assert_eq!((line.text(), line.caret()), ("é", 0));
    line.delete(Step::Back(Reach::Grapheme));
    assert_eq!(line.text(), "é", "nothing before it");
}

#[test]
fn unit_word_steps_stop_at_the_start_of_words() {
    let mut line = plain("uno  dos, tres");
    let mut stops = Vec::new();
    for _ in 0..4 {
        line.step(Step::Back(Reach::Word), Selecting::Moves);
        stops.push(line.caret());
    }
    assert_eq!(stops, [10, 8, 5, 0]);
    line.step(Step::Forward(Reach::Word), Selecting::Extends);
    assert_eq!(line.selection(), 0..5);
    line.delete(Step::Back(Reach::Word));
    assert_eq!(line.text(), "dos, tres");
    line.step(Step::Forward(Reach::Line), Selecting::Moves);
    line.step(Step::Forward(Reach::Word), Selecting::Moves);
    assert_eq!(line.caret(), 9);
}

#[test]
fn unit_a_plain_step_leaves_a_selection_on_its_side() {
    for (step, caret) in [
        (Step::Back(Reach::Grapheme), 1),
        (Step::Forward(Reach::Grapheme), 3),
    ] {
        let mut line = plain("abcd");
        line.place(3, Selecting::Moves);
        line.place(1, Selecting::Extends);
        assert!(line.is_reversed());
        line.step(step, Selecting::Moves);
        assert_eq!((line.caret(), line.selection()), (caret, caret..caret));
    }
}

#[test]
fn unit_a_double_click_selects_the_word_under_it() {
    let mut line = plain("uno dos");
    line.select_word(5);
    assert_eq!(line.copied(), Some("dos"));
    line.select_word(3);
    assert_eq!(line.copied(), Some(" "));
    line.select_all();
    assert_eq!(line.copied(), Some("uno dos"));
    plain("").select_word(0);
}

#[test]
fn unit_letters_typed_in_a_row_are_undone_together_and_redone() {
    let mut line = plain("");
    for letter in ["V", "i", "g", "o"] {
        line.insert(letter);
    }
    line.step(Step::Back(Reach::Line), Selecting::Moves);
    line.insert("A ");
    line.undo();
    assert_eq!((line.text(), line.caret()), ("Vigo", 0));
    line.undo();
    assert_eq!(line.text(), "");
    line.undo();
    line.redo();
    line.redo();
    assert_eq!(line.text(), "A Vigo");
    line.redo();
    line.set_text("Lugo");
    line.undo();
    assert_eq!(line.text(), "A Vigo");
    line.insert("x");
    line.redo();
    assert_ne!(line.text(), "Lugo", "an edit drops what was undone");
}

#[test]
fn unit_the_history_keeps_the_last_steps_only() {
    let mut line = plain("");
    for step in 0..250 {
        line.set_text(&step.to_string());
    }
    for _ in 0..250 {
        line.undo();
    }
    assert_eq!(line.text(), "49");
}

#[test]
fn unit_pasted_lines_become_one() {
    let mut line = plain("");
    line.insert("one\r\ntwo\tthree\u{7}\n");
    assert_eq!(line.text(), "one two three");
    let mut secret = LineEdit::new("", Mask::Bullets);
    secret.insert("ab\ncd\r\n");
    assert_eq!(secret.text(), "abcd");
}

#[test]
fn unit_a_composition_is_marked_until_it_is_committed_and_undone_as_one() {
    let mut line = plain("x");
    let composed = line.compose(1..1, "に");
    assert_eq!((composed.clone(), line.marked()), (1..4, Some(1..4)));
    let composed = line.compose(composed, "にほ");
    assert_eq!((line.text(), line.marked()), ("xにほ", Some(composed)));
    line.insert("日本");
    assert_eq!((line.text(), line.marked()), ("x日本", None));
    line.undo();
    assert_eq!(line.text(), "x");
    line.compose(1..1, "に");
    line.unmark();
    assert_eq!((line.text(), line.marked()), ("xに", None));
    line.compose(1..4, "");
    assert_eq!((line.text(), line.marked()), ("x", None));
}

#[test]
fn unit_a_masked_field_shows_and_hands_out_bullets_only() {
    let mut line = LineEdit::new("pa ss", Mask::Bullets);
    assert_eq!(line.shown(), BULLET.repeat(5));
    line.select_word(0);
    assert_eq!(
        (line.selection(), line.copied()),
        (0..5, None),
        "no word is told apart"
    );
    line.step(Step::Forward(Reach::Line), Selecting::Moves);
    line.delete(Step::Back(Reach::Word));
    assert_eq!(line.text(), "", "a word step takes it all");
    line.insert("ñ1");
    assert_eq!(line.shown_in_utf16(&(0..9)), (BULLET.repeat(2), 0..2));
    assert_eq!(
        (line.to_utf16(&(2..3)), line.from_utf16(&(1..2))),
        (1..2, 2..3)
    );
    line.undo();
    assert_eq!(line.text(), "ñ1", "no earlier text is kept");
    assert!(!format!("{line:?}").contains("ñ1"));
}

#[test]
fn unit_a_secret_can_be_looked_at_but_a_plain_field_never_masked() {
    let mut secret = LineEdit::new("llave", Mask::Bullets);
    secret.reveal(Mask::Revealed);
    assert_eq!(
        (secret.shown().as_ref(), secret.mask()),
        ("llave", Mask::Revealed)
    );
    secret.select_all();
    assert_eq!(secret.copied(), None);
    secret.reveal(Mask::Bullets);
    assert_eq!(secret.shown(), BULLET.repeat(5));
    let mut open = plain("a");
    open.reveal(Mask::Bullets);
    assert_eq!(open.shown(), "a");
}

#[test]
fn unit_text_services_count_in_utf16() {
    let line = plain("a🏴b");
    assert_eq!(line.to_utf16(&(1..5)), 1..3);
    assert_eq!(line.from_utf16(&(1..3)), 1..5);
    assert_eq!(line.shown_in_utf16(&(3..99)), ("b".to_owned(), 3..4));
    assert_eq!(line.to_shown(5), 5);
}

#[derive(Clone, Debug)]
enum Act {
    Insert(String),
    Compose(String),
    Delete(Step),
    Move(Step, bool),
    Place(usize),
    Word(usize),
    Undo,
    Redo,
}

fn step() -> impl Strategy<Value = Step> {
    let reach = prop_oneof![Just(Reach::Grapheme), Just(Reach::Word), Just(Reach::Line)];
    (any::<bool>(), reach).prop_map(|(back, reach)| {
        if back {
            Step::Back(reach)
        } else {
            Step::Forward(reach)
        }
    })
}

fn act() -> impl Strategy<Value = Act> {
    let text = "[a-c ,\u{301}é日👩\u{200d}🚀\n]{0,4}";
    prop_oneof![
        text.prop_map(Act::Insert),
        text.prop_map(Act::Compose),
        step().prop_map(Act::Delete),
        (step(), any::<bool>()).prop_map(|(step, extends)| Act::Move(step, extends)),
        (0usize..40).prop_map(Act::Place),
        (0usize..40).prop_map(Act::Word),
        Just(Act::Undo),
        Just(Act::Redo),
    ]
}

fn run(line: &mut LineEdit, act: Act) {
    match act {
        Act::Insert(text) => line.insert(&text),
        Act::Compose(text) => {
            let over = line.marked().unwrap_or_else(|| line.selection());
            line.compose(over, &text);
        }
        Act::Delete(step) => line.delete(step),
        Act::Move(step, true) => line.step(step, Selecting::Extends),
        Act::Move(step, false) => line.step(step, Selecting::Moves),
        Act::Place(at) => line.place(at, Selecting::Moves),
        Act::Word(at) => line.select_word(at),
        Act::Undo => line.undo(),
        Act::Redo => line.redo(),
    }
}

proptest! {
    /// Whatever is done, every offset can be cut at, and UTF-16 ranges come back where they were.
    #[test]
    fn property_every_offset_stays_on_the_text(
        masked in any::<bool>(), acts in proptest::collection::vec(act(), 0..30),
    ) {
        let mask = if masked { Mask::Bullets } else { Mask::Plain };
        let mut line = LineEdit::new("", mask);
        for act in acts {
            run(&mut line, act);
            let selection = line.selection();
            prop_assert!(line.text().is_char_boundary(selection.start));
            prop_assert!(line.text().is_char_boundary(selection.end));
            prop_assert!(line.shown().is_char_boundary(line.to_shown(line.caret())));
            let there = line.to_utf16(&selection);
            prop_assert_eq!(line.from_utf16(&there), selection);
            prop_assert!(!line.text().contains('\n'));
            if let Some(marked) = line.marked() {
                prop_assert!(line.text().get(marked).is_some());
            }
        }
    }
}
