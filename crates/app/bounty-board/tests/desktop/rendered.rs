/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.911692
+ Revised: 	2026/12/15 10:34:29.042719
*/

//! The window as drawn, dark and light, against reviewed baselines. Baselines are kept per display scale
//! (`…@96dpi.png`): the same window has other pixels at another scale.

use super::{
    capture::{assert_matches, dpi, settled},
    driver::{baselines, post, start},
};
use windows_sys::Win32::UI::WindowsAndMessaging::WM_CLOSE;

fn empty_window(appearance: &str) {
    let mut app = start(&["--appearance", appearance], &[]);
    let window = app.window();
    let image = settled(window);
    let path = baselines().join(format!("empty_window_{appearance}@{}dpi.png", dpi(window)));
    post(window, WM_CLOSE);
    assert!(app.exit().success(), "{}", app.log());
    assert_matches(&image, &path);
}

#[test]
fn rendered_the_empty_window_dark() {
    empty_window("dark");
}

#[test]
fn rendered_the_empty_window_light() {
    empty_window("light");
}
