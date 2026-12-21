/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.436513
+ Revised: 	2026/12/21 14:16:46.891336
*/

//! Colour themes, as the Python app has them (`ui/themes.py`). A theme has a dark palette, a light one, or both;
//! with both it follows the system's light or dark setting. Gruvbox is the default.
//!
//! How a palette colours the window:
//!
//! * Surfaces step up from `bg` (page) to `surface` (cards, chips) to `surface_high` (panels inside cards);
//!   nothing is darker than the page.
//! * `primary` marks what is selected or is the one main action, always as a soft tint of itself
//!   ([`Palette::primary_soft`]); everyday text buttons stay in the text colour with a primary icon.
//! * Status colours are only for statuses, shown as tonal badges ([`Palette::tint`] with [`Palette::ink`]).
//! * Text on a solid fill is whichever of `bg` and `fg` reads better on it ([`Palette::on`]).

mod active;
pub mod catalogue;
mod color;
mod palette;

#[cfg(test)]
mod tests;

pub use active::{activate, active, shown};
pub use catalogue::{DEFAULT_THEME, RENAMED, THEMES, get};
pub use color::{Color, READABLE, SOFT, contrast, mix, readable};
pub use palette::{Palette, Role};

/// A theme as the Settings tab lists it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub dark: Option<&'static Palette>,
    pub light: Option<&'static Palette>,
    /// Catalog key of a note shown after the name ("follows system").
    pub note: Option<&'static str>,
}

/// A theme listed with neither palette: a mistake in the catalogue, refused where it is used.
#[derive(Debug, PartialEq, Eq)]
pub struct NoPalette {
    pub id: &'static str,
}

impl std::fmt::Display for NoPalette {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "theme {:?} has no palette", self.id)
    }
}

impl std::error::Error for NoPalette {}

/// Whether the system shows its windows dark or light.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brightness {
    Dark,
    Light,
}

impl Theme {
    /// The name with its note, in the language in use.
    pub fn label(&self) -> String {
        match self.note {
            Some(note) => format!("{} ({})", self.name, bounty_board_i18n::t(note)),
            None => self.name.to_owned(),
        }
    }

    /// A theme with both palettes follows the system's light or dark setting.
    pub fn follows_system(&self) -> bool {
        self.dark.is_some() && self.light.is_some()
    }

    /// The palette shown when the system is `system`: the dark one when the system is dark or there is no
    /// light one, otherwise the light one.
    pub fn resolve(&self, system: Brightness) -> Result<&'static Palette, NoPalette> {
        match (self.dark, self.light) {
            (Some(dark), _) if system == Brightness::Dark => Ok(dark),
            (Some(dark), None) => Ok(dark),
            (_, Some(light)) => Ok(light),
            (None, None) => Err(NoPalette { id: self.id }),
        }
    }
}
