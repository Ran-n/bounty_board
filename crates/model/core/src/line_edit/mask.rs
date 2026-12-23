/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:53:45.587954
+ Revised: 	2026/12/20 01:53:45.587954
*/

//! A masked field draws a bullet per grapheme instead of its text.

use std::borrow::Cow;
use unicode_segmentation::UnicodeSegmentation;

/// What a masked field draws for each grapheme.
pub const BULLET: &str = "\u{2022}";

/// Whether a field shows its text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mask {
    /// Not a secret.
    #[default]
    Plain,
    /// A secret, drawn as bullets.
    Bullets,
    /// A secret its owner asked to see.
    Revealed,
}

impl Mask {
    pub(super) fn shown(self, text: &str) -> Cow<'_, str> {
        match self {
            Self::Plain | Self::Revealed => Cow::Borrowed(text),
            Self::Bullets => Cow::Owned(BULLET.repeat(text.graphemes(true).count())),
        }
    }

    /// Where byte `offset` of `text` is in what is shown.
    pub(super) fn to_shown(self, text: &str, offset: usize) -> usize {
        match self {
            Self::Plain | Self::Revealed => offset,
            Self::Bullets => {
                let before = text
                    .grapheme_indices(true)
                    .take_while(|(at, _)| *at < offset);
                before.count() * BULLET.len()
            }
        }
    }

    /// Where byte `offset` of what is shown is in `text`.
    pub(super) fn to_text(self, text: &str, offset: usize) -> usize {
        match self {
            Self::Plain | Self::Revealed => offset.min(text.len()),
            Self::Bullets => {
                let at = text.grapheme_indices(true).nth(offset / BULLET.len());
                at.map_or(text.len(), |(at, _)| at)
            }
        }
    }
}
