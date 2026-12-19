/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:29.961712
+ Revised: 	2026/12/16 00:57:01.925740
*/

//! Map pins' sizes (the Python app's `ui/views/map_dots.py`): a round dot centred on the venue, carrying a
//! small glyph, and an optional one-line label ("Porto · 10 OCT") to its right or left. The same pin is used at
//! every zoom; [`crate::place_labels`] decides which labels have room, and where.
//!
//! The pin's box is symmetric around the dot, so centring the box on the venue puts the dot on it; the empty
//! half across from the label takes no taps.

use crate::labels::Side;
use crate::text::{Weight, text_width};
use bounty_board_core::geo::Coordinates;

/// The dot's diameter, in pixels.
pub const DOT: f64 = 16.0;
/// The selected pin's dot is this much bigger, so it stands out.
pub const SELECTED_SCALE: f64 = 1.3;
/// The glyph's size on a plain dot.
pub const GLYPH_SIZE: f64 = 10.0;
/// The dot's outline width.
pub const OUTLINE: f64 = 1.5;
/// Font size of the label (drawn semibold).
pub const LABEL_SIZE: f64 = 11.0;
/// The label's height.
pub const LABEL_HEIGHT: f64 = 18.0;
/// Label padding on each side.
pub const LABEL_PAD: f64 = 6.0;
/// Space between the dot and its label.
pub const LABEL_GAP: f64 = 4.0;

/// Whether a pin is the one selected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Selection {
    #[default]
    Plain,
    Selected,
}

/// What a pin's label is filled with: the map's background, or the pin's own colour when it is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelBackground {
    Map,
    PinFill,
}

/// The dot's diameter.
pub fn dot_size(selection: Selection) -> f64 {
    match selection {
        Selection::Plain => DOT,
        Selection::Selected => DOT * SELECTED_SCALE,
    }
}

/// Rough width of a label with its padding, for sizing the pin and checking for overlap.
pub fn label_width(text: &str) -> f64 {
    text_width(text, LABEL_SIZE, Weight::Bold) + 2.0 * LABEL_PAD
}

/// Which point of a pin's box sits on its venue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Anchor {
    /// The box's centre (Flet's default marker alignment): the box is symmetric around the dot, so the dot is
    /// on the venue. The only anchor a pin uses.
    #[default]
    Centre,
}

/// A pin's label and where it sits inside its box.
#[derive(Clone, Debug, PartialEq)]
pub struct LabelBox {
    /// The one-line text drawn in it ("Porto · 10 OCT").
    pub text: String,
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    pub background: LabelBackground,
}

/// A pin's box and where its dot and label sit inside it, in pixels from its top left corner. The box is
/// centred on the venue.
#[derive(Clone, Debug, PartialEq)]
pub struct PinBox {
    /// The venue the pin stands on.
    pub coordinates: Coordinates,
    /// The point of the box placed on [`Self::coordinates`].
    pub anchor: Anchor,
    pub width: f64,
    pub height: f64,
    pub dot_left: f64,
    pub dot_top: f64,
    /// The dot's diameter.
    pub dot: f64,
    /// The glyph's size, grown with the dot.
    pub glyph: f64,
    /// The label, when the pin has one.
    pub label: Option<LabelBox>,
}

/// The box of a pin centred on `coordinates`, with `label` (none, or empty: just the dot) on `side` of its dot.
pub fn pin_box(
    coordinates: Coordinates,
    selection: Selection,
    label: Option<&str>,
    side: Side,
) -> PinBox {
    let dot = dot_size(selection);
    let label = label.filter(|text| !text.is_empty());
    let reach = dot / 2.0 + label.map_or(0.0, |text| LABEL_GAP + label_width(text));
    let height = dot.max(if label.is_some() { LABEL_HEIGHT } else { 0.0 });
    let background = match selection {
        Selection::Plain => LabelBackground::Map,
        Selection::Selected => LabelBackground::PinFill,
    };
    PinBox {
        coordinates,
        anchor: Anchor::Centre,
        width: 2.0 * reach,
        height,
        dot_left: reach - dot / 2.0,
        dot_top: (height - dot) / 2.0,
        dot,
        glyph: GLYPH_SIZE * dot / DOT,
        label: label.map(|text| LabelBox {
            text: text.to_owned(),
            left: match side {
                Side::Right => reach + dot / 2.0 + LABEL_GAP,
                Side::Left => 0.0,
            },
            top: (height - LABEL_HEIGHT) / 2.0,
            width: label_width(text),
            height: LABEL_HEIGHT,
            background,
        }),
    }
}
