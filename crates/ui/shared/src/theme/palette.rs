/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.552284
+ Revised: 	2026/12/20 16:18:43.302870
*/

//! One palette: the page, surfaces, text, accent and the status colours.

use super::color::{BLACK, Color, READABLE, SOFT, WHITE, contrast, mix, readable};
use gpui::Hsla;

/// A status colour's meaning, used by badges and icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    New,
    Changed,
    Soon,
    Info,
    Removed,
    Danger,
    Accent,
}

impl Role {
    pub const ALL: [Self; 7] = [
        Self::New,
        Self::Changed,
        Self::Soon,
        Self::Info,
        Self::Removed,
        Self::Danger,
        Self::Accent,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub bg: Color,
    pub surface: Color,
    pub surface_high: Color,
    pub outline: Color,
    pub fg: Color,
    pub fg_dim: Color,
    pub primary: Color,
    pub red: Color,
    pub orange: Color,
    pub yellow: Color,
    pub green: Color,
    pub aqua: Color,
    pub blue: Color,
    pub purple: Color,
    pub gray: Color,
    pub dark: bool,
}

impl Palette {
    /// The colour of a status.
    pub fn role(&self, role: Role) -> Color {
        match role {
            Role::New => self.green,
            Role::Changed => self.yellow,
            Role::Soon => self.orange,
            Role::Info => self.blue,
            Role::Removed => self.gray,
            Role::Danger => self.red,
            Role::Accent => self.primary,
        }
    }

    /// Background of a tonal badge: a little of the status colour over a card.
    pub fn tint(&self, role: Role) -> Color {
        mix(self.role(role), self.surface, SOFT)
    }

    /// Text of a tonal badge: the status colour, made readable on its tint.
    pub fn ink(&self, role: Role) -> Color {
        let toward = if self.dark { WHITE } else { BLACK };
        readable(self.role(role), self.tint(role), toward, READABLE)
    }

    /// Text or icon colour on a solid `fill`: `bg` or `fg`, whichever reads better.
    pub fn on(&self, fill: Color) -> Color {
        if contrast(self.bg, fill) >= contrast(self.fg, fill) {
            self.bg
        } else {
            self.fg
        }
    }

    /// Selected chips, the selected tab and tonal buttons: primary tinted into the page.
    pub fn primary_soft(&self) -> Color {
        mix(self.primary, self.bg, SOFT)
    }

    /// What an empty field says: dimmer than a label, so that it isn't taken for a value.
    pub fn hint(&self) -> Hsla {
        Hsla::from(self.fg_dim).opacity(0.75)
    }

    /// Words that open something: the primary colour, made readable on a card and on the page.
    pub fn link(&self) -> Color {
        let toward = if self.dark { WHITE } else { BLACK };
        let on_card = readable(self.primary, self.surface, toward, READABLE);
        readable(on_card, self.bg, toward, READABLE)
    }
}
