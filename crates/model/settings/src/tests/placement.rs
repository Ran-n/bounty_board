/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 10:57:29.732405
+ Revised: 	2026/12/20 11:52:10.991039
*/

//! Where the window opens: the rules of `tests/ui/test_app.py`.

use crate::placement::{Fills, Frame, LEAST_HEIGHT, LEAST_WIDTH, is_on_screen};
use crate::view_state::{WindowPlacement, WindowSize};

const SCREEN: Frame = frame(0.0, 0.0, 1920.0, 1080.0);

const fn frame(left: f64, top: f64, width: f64, height: f64) -> Frame {
    Frame {
        left,
        top,
        width,
        height,
    }
}

fn saved_at(left: f64, top: f64) -> WindowPlacement {
    WindowPlacement {
        width: WindowSize::from(1000.0),
        height: WindowSize::from(700.0),
        left: Some(left),
        top: Some(top),
        maximized: false,
    }
}

#[test]
fn test_default_placement_lets_the_os_place_the_window() {
    let opened = WindowPlacement::default().on(&[SCREEN]);
    assert_eq!(opened.opening_size(), (1180.0, 820.0));
    assert_eq!(opened.position(), None);
    assert_eq!((LEAST_WIDTH, LEAST_HEIGHT), (760.0, 520.0));
}

#[test]
fn test_saved_placement_is_restored_but_never_below_the_minimum() {
    let saved = WindowPlacement {
        width: WindowSize::from(300.0),
        height: WindowSize::from(900.0),
        left: Some(40.0),
        top: Some(50.0),
        maximized: true,
    };
    let opened = saved.on(&[SCREEN]);
    assert_eq!(opened.opening_size(), (LEAST_WIDTH, 900.0));
    assert_eq!(opened.position(), Some((40.0, 50.0)));
    assert!(opened.maximized);
}

/// The remembered position was restored blindly: with the second monitor gone the window opened off-screen.
#[test]
fn regression_a_position_on_an_unplugged_monitor_falls_back_to_the_default() {
    let saved = saved_at(2500.0, 100.0);
    let opened = saved.on(&[SCREEN]);
    assert_eq!((opened.left, opened.top), (None, None));
    assert_eq!(opened.opening_size(), (1000.0, 700.0), "the size stays");
}

#[test]
fn test_a_position_mostly_on_a_monitor_is_kept() {
    let two = [SCREEN, frame(-1920.0, 0.0, 1920.0, 1080.0)];
    for (left, top) in [(100.0, 50.0), (-300.0, 50.0), (1000.0, 600.0)] {
        assert_eq!(saved_at(left, top).on(&two).position(), Some((left, top)));
    }
}

#[test]
fn test_a_position_is_kept_when_the_monitors_cannot_be_listed() {
    let opened = saved_at(2500.0, 100.0).on(&[]);
    assert_eq!(opened.position(), Some((2500.0, 100.0)));
}

#[test]
fn test_is_on_screen_counts_the_share_of_the_window_on_any_monitor() {
    let one = frame(0.0, 0.0, 1000.0, 1000.0);
    let two = [one, frame(1000.0, 0.0, 1000.0, 1000.0)];
    assert!(
        is_on_screen(&frame(800.0, 0.0, 400.0, 400.0), &two),
        "straddles two monitors"
    );
    assert!(
        !is_on_screen(&frame(900.0, 0.0, 400.0, 400.0), &[one]),
        "a quarter shown"
    );
    assert!(!is_on_screen(&frame(0.0, 0.0, 400.0, 400.0), &[]));
}

#[test]
fn unit_a_move_and_a_resize_are_remembered_and_a_maximized_window_keeps_its_normal_place() {
    let mut placement = WindowPlacement::default();
    let normal = frame(25.0, 35.0, 1400.0, 900.0);
    placement.track(&normal, Fills::Nothing);
    placement.track(&normal, Fills::Screen);
    let expected = WindowPlacement {
        width: WindowSize::from(1400.0),
        height: WindowSize::from(900.0),
        left: Some(25.0),
        top: Some(35.0),
        maximized: true,
    };
    assert_eq!(placement, expected);
}

#[test]
fn test_a_window_without_a_size_keeps_the_remembered_one_but_tracks_its_position() {
    let mut placement = WindowPlacement::default();
    placement.track(&frame(30.0, 40.0, 0.0, 0.0), Fills::Nothing);
    assert_eq!(placement.opening_size(), (1180.0, 820.0));
    assert_eq!(placement.position(), Some((30.0, 40.0)));
}
