/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 12:00:42.802654
+ Revised: 	2026/12/22 12:26:28.444381
*/

//! Where the window opens, from the 0.x app's whole window to gpui's inside, on made-up screens.

use super::{Opening, Screen, inside_size, least_inside, listed, opening, whole_of};
use bounty_board_core::log_capture::logs_at;
use bounty_board_settings::{
    Border, Frame,
    view_state::{WindowPlacement, WindowSize},
};
use gpui::{Bounds, TestAppContext, point, px, size};

/// Windows 10's frame at 100 %: 8 px each side, the title bar 31 px over the inside, as gpui splits it.
const AT_100: Border = Border {
    left: 8.0,
    top: 19.0,
    right: 8.0,
    bottom: 20.0,
};

const fn frame(left: f64, top: f64, width: f64, height: f64) -> Frame {
    Frame {
        left,
        top,
        width,
        height,
    }
}

fn screen(area: Frame, scale: f64) -> Screen {
    Screen {
        area,
        scale,
        border: AT_100,
        main: false,
        display: None,
    }
}

/// This PC's screens as the 0.x app measured them: the main one, one left of it, one at 150 % above right.
fn screens() -> Vec<Screen> {
    vec![
        screen(frame(-2560.0, 0.0, 2560.0, 1440.0), 1.0),
        screen(frame(2666.0, -908.0, 960.0, 1706.0), 1.5),
        Screen {
            main: true,
            ..screen(frame(0.0, 0.0, 2560.0, 1440.0), 1.0)
        },
        screen(frame(2560.0, -594.0, 1440.0, 2560.0), 1.0),
    ]
}

fn left_at(left: f64, top: f64, width: f64, height: f64) -> WindowPlacement {
    WindowPlacement {
        width: WindowSize::from(width),
        height: WindowSize::from(height),
        left: Some(left),
        top: Some(top),
        maximized: false,
    }
}

/// The trial on a copy of the user's data: 0.x's window snapped to the right half of the main screen (1273, 0) was
/// opened with its inside there, the title bar off the top of the screen.
#[test]
fn regression_the_whole_window_0x_left_opens_with_its_inside_within_the_frame() {
    let opened = opening(&left_at(1273.0, 0.0, 1294.0, 1407.0), &screens());
    assert_eq!(opened.inside, Some(frame(1281.0, 19.0, 1278.0, 1368.0)));
}

#[test]
fn unit_what_gpui_says_of_its_inside_is_kept_as_the_whole_window() {
    let inside = Bounds::new(point(px(1281.0), px(19.0)), size(px(1278.0), px(1368.0)));
    assert_eq!(
        whole_of(inside, &AT_100),
        frame(1273.0, 0.0, 1294.0, 1407.0)
    );
}

/// gpui kept every window on the main screen when it wasn't told the screen: one 0.x left on another opened in the
/// middle of the main one, and that place was saved over the one it was left at.
#[gpui::test]
fn regression_a_place_on_another_screen_of_the_same_scale_opens_there(cx: &mut TestAppContext) {
    let mut screens = screens();
    let named = cx.update(|cx| cx.displays()[0].id());
    screens[0].display = Some(named);
    let opened = opening(&left_at(-1500.0, 100.0, 1180.0, 820.0), &screens);
    let wanted = Opening {
        inside: Some(frame(-1492.0, 119.0, 1164.0, 781.0)),
        display: Some(named),
    };
    assert_eq!(opened, wanted);
}

#[test]
fn test_a_place_on_a_screen_of_another_scale_is_centred_on_the_main_one() {
    let (opened, logged) = logs_at(tracing::Level::INFO, || {
        opening(&left_at(2800.0, -900.0, 700.0, 400.0), &screens())
    });
    assert_eq!(opened.inside, None);
    assert!(
        logged.contains("on a screen at 1.5x, the main one is at 1x: centred"),
        "{logged}"
    );
}

/// The 0.x app measured each screen in its own scale: the 150 % screen above right overlaps the one at 100 % beside it.
#[test]
fn test_where_two_screens_overlap_the_one_at_the_main_scale_is_taken() {
    let opened = opening(&left_at(2700.0, 300.0, 1180.0, 820.0), &screens());
    assert_eq!(opened.inside, Some(frame(2708.0, 319.0, 1164.0, 781.0)));
}

#[test]
fn test_a_window_never_moved_and_one_with_no_screen_listed() {
    let centred = opening(&WindowPlacement::default(), &screens());
    assert_eq!(centred.inside, None);
    let unlisted = opening(&left_at(40.0, 0.0, 900.0, 640.0), &[]);
    assert_eq!(unlisted.inside.map(|inside| inside.width > 0.0), Some(true));
    assert_eq!(unlisted.display, None);
}

#[test]
fn unit_the_least_and_the_centred_inside_are_the_whole_window_less_the_main_frame() {
    assert_eq!(least_inside(&screens()), (744.0, 481.0));
    let moved = left_at(2800.0, -900.0, 1180.0, 820.0);
    assert_eq!(inside_size(&moved, &screens()), (1164.0, 781.0));
    let never_moved = WindowPlacement::default();
    let inside = inside_size(&never_moved, &screens());
    assert_eq!(
        inside,
        (1180.0, 820.0),
        "the inside the app always opened with"
    );
}

#[test]
fn test_windows_listing_no_monitor_is_a_warning_and_an_empty_list() {
    let (screens, log) = logs_at(tracing::Level::WARN, || listed(Vec::new()));
    assert_eq!(screens, []);
    assert!(log.contains("could not list the monitors"), "{log}");
    let (kept, quiet) = logs_at(tracing::Level::WARN, || listed(self::screens()));
    assert_eq!(kept.len(), 4);
    assert!(quiet.is_empty(), "{quiet}");
}
