/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:10.765274
+ Revised: 	2026/12/20 02:48:10.765274
*/

//! The colours of a button, from its kind, whether it works, and the palette.
//!
//! The primary colour marks the one main action, as a soft tint of itself; everyday buttons stay in the text colour
//! with a primary icon, so a row of actions doesn't turn into a wall of accent colour. Every kind is dimmed the same
//! way when it is disabled.

use crate::{
    style::{DIMMED, DIMMED_FILL},
    theme::{Color, Palette, mix},
};
use gpui::Hsla;

/// Whether a control works, or is drawn dimmed and takes no click.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Availability {
    #[default]
    Enabled,
    Disabled,
}

impl Availability {
    pub fn is_enabled(self) -> bool {
        self == Self::Enabled
    }
}

/// A condition such as "not checking" reads as whether the control works.
impl From<bool> for Availability {
    fn from(enabled: bool) -> Self {
        if enabled {
            Self::Enabled
        } else {
            Self::Disabled
        }
    }
}

/// The colours of a box that holds a value: a field, a dropdown.
pub(crate) struct BoxLook {
    pub(crate) text: Hsla,
    /// Its label, icons and units.
    pub(crate) dim: Hsla,
    pub(crate) fill: Color,
    pub(crate) edge: Color,
}

/// The look of a box; `edge` is its edge's colour when something is to be said with it (in use, wrong).
pub(crate) fn box_look(
    availability: Availability,
    edge: Option<Color>,
    palette: &Palette,
) -> BoxLook {
    let edge = edge.unwrap_or_else(|| mix(palette.fg, palette.outline, 0.12));
    if availability.is_enabled() {
        return BoxLook {
            text: palette.fg.into(),
            dim: palette.fg_dim.into(),
            fill: palette.bg,
            edge,
        };
    }
    let faint = Hsla::from(palette.fg).opacity(DIMMED);
    BoxLook {
        text: faint,
        dim: faint,
        fill: palette.surface,
        edge: palette.outline,
    }
}

/// How much a button stands out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emphasis {
    /// The one main action of its place.
    Primary,
    /// An outlined button.
    Secondary,
    /// A text button, for rows of actions on cards.
    Quiet,
    /// A text button in the accent colour.
    Accent,
    /// Deletes or cancels something.
    Danger,
}

impl Emphasis {
    pub const ALL: [Self; 5] = [
        Self::Primary,
        Self::Secondary,
        Self::Quiet,
        Self::Accent,
        Self::Danger,
    ];
}

/// The colours a button is drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub fill: Option<Hsla>,
    pub text: Hsla,
    pub icon: Hsla,
    pub edge: Option<Hsla>,
    /// The fill under the pointer.
    pub hover: Hsla,
}

/// How a button of this `emphasis` looks.
pub fn look(emphasis: Emphasis, availability: Availability, palette: &Palette) -> Look {
    let enabled = enabled(emphasis, palette);
    if availability.is_enabled() {
        return enabled;
    }
    let (text, fill) = match emphasis {
        Emphasis::Accent => (palette.primary, palette.fg),
        _ => (palette.fg, palette.fg),
    };
    let dimmed = Hsla::from(text).opacity(DIMMED);
    let faint = Hsla::from(fill).opacity(DIMMED_FILL);
    Look {
        fill: enabled.fill.map(|_| faint),
        text: dimmed,
        icon: dimmed,
        edge: enabled.edge.map(|_| faint),
        hover: enabled.fill.map_or(gpui::transparent_black(), |_| faint),
    }
}

fn enabled(emphasis: Emphasis, palette: &Palette) -> Look {
    let (fg, primary) = (Hsla::from(palette.fg), Hsla::from(palette.primary));
    let quiet = Look {
        fill: None,
        text: fg,
        icon: primary,
        edge: None,
        hover: fg.opacity(0.08),
    };
    match emphasis {
        Emphasis::Primary => Look {
            fill: Some(palette.primary_soft().into()),
            edge: Some(mix(palette.primary, palette.bg, 0.45).into()),
            hover: mix(palette.primary, palette.bg, 0.34).into(),
            ..quiet
        },
        Emphasis::Secondary => Look {
            edge: Some(mix(palette.fg, palette.outline, 0.12).into()),
            ..quiet
        },
        Emphasis::Quiet => quiet,
        Emphasis::Accent => Look {
            text: primary,
            hover: primary.opacity(0.12),
            ..quiet
        },
        Emphasis::Danger => {
            let ink = Hsla::from(palette.on(palette.red));
            Look {
                fill: Some(palette.red.into()),
                text: ink,
                icon: ink,
                edge: None,
                hover: mix(palette.red, palette.fg, 0.85).into(),
            }
        }
    }
}

#[cfg(test)]
#[path = "look_tests.rs"]
mod tests;
