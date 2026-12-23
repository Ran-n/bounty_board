/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 12:54:42.180636
+ Revised: 	2026/12/20 13:05:18.764595
*/

//! What is selected of a text that can't be changed.

use crate::line_edit::{Reach, Selecting, Step};
use crate::selection::Selection;
use proptest::prelude::*;

fn of(text: &str) -> Selection {
    let mut selection = Selection::default();
    selection.show(text);
    selection
}

#[test]
fn unit_a_drag_selects_either_way_and_a_press_lets_go() {
    let mut line = of("Venue: Hall A → Hall B");
    assert_eq!(line.copied(), None);
    line.place(13, Selecting::Moves);
    line.place(7, Selecting::Extends);
    assert_eq!((line.range(), line.copied()), (7..13, Some("Hall A")));
    line.place(5, Selecting::Extends);
    assert_eq!(line.copied(), Some(": Hall A"));
    line.place(3, Selecting::Moves);
    assert_eq!((line.range(), line.copied()), (3..3, None));
}

#[test]
fn unit_a_word_everything_and_steps_are_selected_over_several_lines() {
    let mut body = of("Vigo moved\nHall B, 10:00");
    body.select_word(12);
    assert_eq!(body.copied(), Some("Hall"));
    body.extend(Step::Forward(Reach::Word));
    assert_eq!(body.copied(), Some("Hall "));
    body.extend(Step::Back(Reach::Grapheme));
    assert_eq!(body.copied(), Some("Hall"));
    body.extend(Step::Back(Reach::Line));
    assert_eq!(body.copied(), Some("Vigo moved\n"));
    body.select_all();
    assert_eq!(body.copied(), Some("Vigo moved\nHall B, 10:00"));
}

#[test]
fn unit_another_text_has_nothing_selected_and_the_same_one_keeps_it() {
    let mut line = of("Hall A");
    line.select_all();
    line.show("Hall A");
    assert_eq!(line.copied(), Some("Hall A"));
    line.show("A");
    assert_eq!((line.range(), line.copied()), (0..0, None));
    line.show("");
    line.select_word(0);
    line.select_all();
    assert_eq!(line.copied(), None);
}

proptest! {
    #[test]
    fn property_what_is_selected_never_cuts_a_letter(text in ".{0,12}", from in 0usize..60, to in 0usize..60) {
        let mut line = of(&text);
        line.place(from, Selecting::Moves);
        line.place(to, Selecting::Extends);
        let range = line.range();
        prop_assert!(text.is_char_boundary(range.start) && text.is_char_boundary(range.end));
        prop_assert_eq!(line.copied().unwrap_or_default(), &text[range]);
    }
}
