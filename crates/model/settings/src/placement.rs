/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 10:57:28.864598
+ Revised: 	2026/12/22 12:14:01.572871
*/

//! Where the window opens, from where it was left: the remembered size, never under the least one, and the remembered
//! position while it is still on a screen (a monitor may have been unplugged since). Sizes and places are the whole
//! window's, its frame included, as the 0.x app kept them; [`Border`] turns them into the inside gpui takes and gives.

use crate::view_state::{WindowPlacement, WindowSize};

/// The least the whole window may be, its frame included, in pixels at 100 % (the 0.x app's least).
pub const LEAST_WIDTH: f64 = 760.0;
pub const LEAST_HEIGHT: f64 = 520.0;
/// Share of the window that must lie on some screen for its remembered position to be used.
pub const MIN_VISIBLE_SHARE: f64 = 0.5;

/// A rectangle in the window's own pixels: a screen, or the window on one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

impl Frame {
    /// The area this has in common with `other`.
    fn shared_with(&self, other: &Self) -> f64 {
        let across = shared(self.left, self.width, other.left, other.width);
        let down = shared(self.top, self.height, other.top, other.height);
        across * down
    }
}

impl Frame {
    /// The middle of this.
    pub fn centre(&self) -> (f64, f64) {
        (self.left + self.width / 2.0, self.top + self.height / 2.0)
    }

    /// Whether `point` lies on this (its right and bottom edges are the next screen's).
    pub fn holds(&self, (x, y): (f64, f64)) -> bool {
        (self.left..self.left + self.width).contains(&x)
            && (self.top..self.top + self.height).contains(&y)
    }

    /// The inside of a window that is this whole, `border` around it.
    #[must_use]
    pub fn inside(&self, border: &Border) -> Self {
        Self {
            left: self.left + border.left,
            top: self.top + border.top,
            width: self.width - border.left - border.right,
            height: self.height - border.top - border.bottom,
        }
    }

    /// The whole window around this inside, `border` around it.
    #[must_use]
    pub fn around(&self, border: &Border) -> Self {
        Self {
            left: self.left - border.left,
            top: self.top - border.top,
            width: self.width + border.left + border.right,
            height: self.height + border.top + border.bottom,
        }
    }
}

/// How far a window's frame reaches past its inside on each side, as gpui reckons it (Windows' frame, title bar
/// included, split evenly between left and right and between top and bottom), in the pixels of its screen's scale.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Border {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Border {
    /// gpui's split of a frame `across` and `down` device pixels wider and taller than the inside, on a screen of
    /// `scale`: the halves rounded down on the left and top.
    pub fn split(across: i32, down: i32, scale: f64) -> Self {
        let (left, top) = (across / 2, down / 2);
        Self {
            left: f64::from(left) / scale,
            top: f64::from(top) / scale,
            right: f64::from(across - left) / scale,
            bottom: f64::from(down - top) / scale,
        }
    }
}

/// How much of a side that starts at `a` lies on one that starts at `b`.
fn shared(a: f64, a_long: f64, b: f64, b_long: f64) -> f64 {
    ((a + a_long).min(b + b_long) - a.max(b)).max(0.0)
}

/// Whether at least [`MIN_VISIBLE_SHARE`] of `window` lies on `screens`.
pub fn is_on_screen(window: &Frame, screens: &[Frame]) -> bool {
    let area = window.width.max(1.0) * window.height.max(1.0);
    let shown: f64 = screens
        .iter()
        .map(|screen| window.shared_with(screen))
        .sum();
    shown / area >= MIN_VISIBLE_SHARE
}

/// Whether the window fills its screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fills {
    Screen,
    Nothing,
}

impl WindowPlacement {
    /// The size to open at: the remembered one, never under the least.
    pub fn opening_size(&self) -> (f64, f64) {
        (
            self.width.pixels().max(LEAST_WIDTH),
            self.height.pixels().max(LEAST_HEIGHT),
        )
    }

    /// Where to open, when the window was ever moved; else the system places it.
    pub fn position(&self) -> Option<(f64, f64)> {
        self.left.zip(self.top)
    }

    /// The whole window to open, when it was ever moved.
    pub fn whole(&self) -> Option<Frame> {
        let (left, top) = self.position()?;
        let (width, height) = self.opening_size();
        Some(Frame {
            left,
            top,
            width,
            height,
        })
    }

    /// The placement to open with on `screens`: this one, its position forgotten when it is on none of them (logged).
    /// With no screens known (they couldn't be listed) the position is trusted.
    #[must_use]
    pub fn on(&self, screens: &[Frame]) -> Self {
        let Some(window) = self.whole() else {
            return self.clone();
        };
        if screens.is_empty() || is_on_screen(&window, screens) {
            return self.clone();
        }
        let (left, top) = (window.left, window.top);
        tracing::warn!(target: "bounty_board::window", "saved window position ({left}, {top}) is on no monitor: using the default");
        Self {
            left: None,
            top: None,
            ..self.clone()
        }
    }

    /// The whole window is now at `window` (its normal place, also while it `fills` the screen). A window without a
    /// size, as one being put away may report, keeps the remembered one.
    pub fn track(&mut self, window: &Frame, fills: Fills) {
        self.maximized = fills == Fills::Screen;
        if window.width > 0.0 && window.height > 0.0 {
            self.width = WindowSize::from(window.width);
            self.height = WindowSize::from(window.height);
        }
        self.left = Some(window.left);
        self.top = Some(window.top);
    }
}
