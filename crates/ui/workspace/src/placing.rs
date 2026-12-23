/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 12:00:42.734736
+ Revised: 	2026/12/22 12:26:29.103792
*/

//! Where the window opens and what is remembered of its place, in the 0.x app's terms: the whole window, its frame
//! included, in pixels of its screen's own scale ([`WindowPlacement`]). gpui takes and gives the window's inside
//! instead, its frame split evenly between the sides ([`Border`]); and it keeps a new window on the main screen unless
//! told the screen to open on ([`Opening::display`]) (`docs/design-decisions.md`, "The window opens where 0.x left
//! it").
//!
//! gpui sizes a new window in the main screen's scale whatever screen it goes to, so a place on a screen of another
//! scale can't be given to it: the window then opens in the middle of the main screen, and the place is kept for when
//! it is moved.

use bounty_board_settings::{
    Border, Frame, LEAST_HEIGHT, LEAST_WIDTH, view_state::WindowPlacement,
};
use gpui::{App, Bounds, DisplayId, Pixels, Window};

const TARGET: &str = "bounty_board::window";

/// A connected screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    /// Its whole area, in its own scale's pixels (as gpui and the 0.x app measure it).
    pub area: Frame,
    pub scale: f64,
    /// The frame of a window on it.
    pub border: Border,
    pub main: bool,
    /// gpui's name for it, when gpui lists it.
    pub display: Option<DisplayId>,
}

/// The inside the window opens with, and the screen to open it on; none: gpui centres it on the main screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Opening {
    pub inside: Option<Frame>,
    pub display: Option<DisplayId>,
}

/// Where the window `placement` remembers opens on `screens`: its inside, on the screen that holds its middle, when
/// that screen has the main screen's scale (one that has goes first when several hold it).
pub fn opening(placement: &WindowPlacement, screens: &[Screen]) -> Opening {
    let centred = Opening {
        inside: None,
        display: None,
    };
    let Some(whole) = placement.whole() else {
        return centred;
    };
    let main_scale = screens
        .iter()
        .find(|screen| screen.main)
        .map(|main| main.scale);
    // The 0.x app measured each screen in its own scale, so screens of different scales may overlap: one at the main
    // screen's scale, which gpui can open on, goes first.
    let holding = screens
        .iter()
        .filter(|screen| screen.area.holds(whole.centre()));
    let Some(screen) = holding.min_by_key(|screen| Some(screen.scale) != main_scale) else {
        // on no screen listed (none could be): gpui's main screen is asked
        let inside = whole.inside(&main_border(screens));
        return Opening {
            inside: Some(inside),
            display: None,
        };
    };
    if let Some(to) = main_scale
        && (to - screen.scale).abs() > f64::EPSILON
    {
        let from = screen.scale;
        tracing::info!(target: TARGET, "the window's place is on a screen at {from}x, the main one is at {to}x: centred");
        return centred;
    }
    Opening {
        inside: Some(whole.inside(&screen.border)),
        display: screen.display,
    }
}

/// The inside of the window `placement` remembers, on the main screen (where gpui centres it). A placement no window
/// ever gave (no position: the defaults, or a 0.x window never moved) has the inside the app always opened with.
pub fn inside_size(placement: &WindowPlacement, screens: &[Screen]) -> (f64, f64) {
    let (width, height) = placement.opening_size();
    if placement.position().is_none() {
        return (width, height);
    }
    let border = main_border(screens);
    (
        width - border.left - border.right,
        height - border.top - border.bottom,
    )
}

/// The least inside of the window: the least whole window, less the main screen's frame.
pub fn least_inside(screens: &[Screen]) -> (f64, f64) {
    let border = main_border(screens);
    (
        LEAST_WIDTH - border.left - border.right,
        LEAST_HEIGHT - border.top - border.bottom,
    )
}

fn main_border(screens: &[Screen]) -> Border {
    let main = screens.iter().find(|screen| screen.main);
    main.map_or_else(|| border_at(1.0), |screen| screen.border)
}

/// The whole window around gpui's inside `bounds`, `border` its frame.
pub fn whole_of(bounds: Bounds<Pixels>, border: &Border) -> Frame {
    frame(bounds).around(border)
}

/// `bounds` as a [`Frame`].
pub fn frame(bounds: Bounds<Pixels>) -> Frame {
    Frame {
        left: f32::from(bounds.origin.x).into(),
        top: f32::from(bounds.origin.y).into(),
        width: f32::from(bounds.size.width).into(),
        height: f32::from(bounds.size.height).into(),
    }
}

/// The frame of `window` on the screen it is on now.
pub fn border_of(window: &Window) -> Border {
    border_at(f64::from(window.scale_factor()))
}

/// Every connected screen, each in its own scale, gpui's name for it beside it. None (logged) when Windows lists none.
#[cfg(windows)]
pub fn screens(cx: &App) -> Vec<Screen> {
    let displays = cx.displays();
    let mut screens = monitors::listed();
    for screen in &mut screens {
        let listed = displays
            .iter()
            .find(|display| same_area(&frame(display.bounds()), &screen.area));
        screen.display = listed.map(|display| display.id());
    }
    listed(screens)
}

/// `screens`, with a warning when there are none.
fn listed(screens: Vec<Screen>) -> Vec<Screen> {
    if screens.is_empty() {
        tracing::warn!(target: TARGET, "could not list the monitors");
    }
    screens
}

/// Off Windows, gpui's screens, the first the main one, at 1x and with no frame.
#[cfg(not(windows))]
pub fn screens(cx: &App) -> Vec<Screen> {
    let displays = cx.displays();
    let screens = displays.iter().enumerate().map(|(at, display)| Screen {
        area: frame(display.bounds()),
        scale: 1.0,
        border: Border::default(),
        main: at == 0,
        display: Some(display.id()),
    });
    listed(screens.collect())
}

/// gpui works out a screen's area in `f32`, Windows' here in `f64`: the same area to within a pixel.
fn same_area(gpui: &Frame, windows: &Frame) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() < 0.5;
    near(gpui.left, windows.left)
        && near(gpui.top, windows.top)
        && near(gpui.width, windows.width)
        && near(gpui.height, windows.height)
}

#[cfg(windows)]
pub use monitors::border_at;

/// Off Windows, no frame is known.
#[cfg(not(windows))]
pub fn border_at(_scale: f64) -> Border {
    Border::default()
}

#[cfg(windows)]
mod monitors;

#[cfg(test)]
mod tests;
