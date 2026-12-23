/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:14.523751
+ Revised: 	2026/12/23 15:00:29.604690
*/

//! Asking where to save a file.

use super::window;
use crate::pick;
use gpui::{AppContext, TestAppContext};
use std::{cell::RefCell, path::PathBuf, rc::Rc};

/// Where the file goes when the dialog answers `picked`.
fn saved_to(cx: &mut TestAppContext, picked: Option<&str>) -> Vec<PathBuf> {
    let (view, cx) = window(cx);
    let places: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
    let put = Rc::clone(&places);
    view.update(cx, |_, cx| {
        pick::save_file("tournaments.ics", cx, move |_, place, _| {
            put.borrow_mut().push(place);
        });
    });
    cx.run_until_parked();
    assert!(cx.did_prompt_for_new_path(), "the system's own dialog");
    let picked = picked.map(PathBuf::from);
    cx.simulate_new_path_selection(|_| picked);
    cx.run_until_parked();
    places.take()
}

#[gpui::test]
fn unit_the_place_picked_keeps_the_files_kind(cx: &mut TestAppContext) {
    let kept = [
        ("C:/cal/mine.ics", "C:/cal/mine.ics"),
        ("C:/cal/mine", "C:/cal/mine.ics"),
        ("C:/cal/mine.txt", "C:/cal/mine.txt.ics"),
    ];
    for (typed, whole) in kept {
        assert_eq!(saved_to(cx, Some(typed)), [PathBuf::from(whole)], "{typed}");
    }
}

#[gpui::test]
fn unit_a_cancelled_dialog_saves_nothing(cx: &mut TestAppContext) {
    assert_eq!(saved_to(cx, None), Vec::<PathBuf>::new());
}

#[gpui::test]
fn unit_a_file_picked_for_a_view_that_is_gone_is_let_go(cx: &mut TestAppContext) {
    let view = cx.new(|_| super::Blank);
    view.update(cx, |_, cx| {
        pick::save_file("a.zip", cx, |_, _, _| panic!("there is nobody to save it"));
    });
    drop(view);
    cx.run_until_parked();
    cx.simulate_new_path_selection(|_| Some(PathBuf::from("C:/a.zip")));
    cx.run_until_parked();
}
