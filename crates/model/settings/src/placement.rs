/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 10:57:28.864598
+ Revised: 	2026/12/20 11:52:10.963095
*/

//! Where the window opens, from where it was left: the remembered size, never under the least one, and the remembered
//! position while it is still on a screen (a monitor may have been unplugged since).

use crate::view_state::{WindowPlacement, WindowSize};

/// The least inside the window may have, in pixels at 100 %.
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

    /// The placement to open with on `screens`: this one, its position forgotten when it is on none of them (logged).
    /// With no screens known (they couldn't be listed) the position is trusted.
    #[must_use]
    pub fn on(&self, screens: &[Frame]) -> Self {
        let Some((left, top)) = self.position() else {
            return self.clone();
        };
        let (width, height) = self.opening_size();
        let window = Frame {
            left,
            top,
            width,
            height,
        };
        if screens.is_empty() || is_on_screen(&window, screens) {
            return self.clone();
        }
        tracing::warn!(target: "bounty_board::window", "saved window position ({left}, {top}) is on no monitor: using the default");
        Self {
            left: None,
            top: None,
            ..self.clone()
        }
    }

    /// The window is now at `window` (its normal place, also while it `fills` the screen). A window without a size, as
    /// one being put away may report, keeps the remembered one.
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
