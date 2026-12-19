/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:30.758808
+ Revised: 	2026/12/15 19:35:30.758808
*/

//! Rough rendered widths of one line of text, for sizing pins without asking the window.

use crate::wide::WIDE;

/// Average character width per font size at the regular weight, a little generous so estimates err wide.
pub const EM_REGULAR: f64 = 0.52;
/// Average character width per font size in bold, a little generous so estimates err wide.
pub const EM_BOLD: f64 = 0.6;
/// Width of a full-width character (Japanese, Chinese, Korean) per font size: a whole em.
pub const EM_WIDE: f64 = 1.0;

/// The weight a text is drawn in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Weight {
    #[default]
    Regular,
    Bold,
}

/// Whether `c` is full width: its East Asian Width is W or F, as Python 3.12's `unicodedata` (Unicode 15.0)
/// says.
pub fn is_wide(c: char) -> bool {
    let code = u32::from(c);
    WIDE.binary_search_by(|&(first, last)| {
        if last < code {
            std::cmp::Ordering::Less
        } else if first > code {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    })
    .is_ok()
}

/// Rough rendered width of one line of `text` at font `size`; every character (code point) counts as the
/// weight's average width, a full-width one as a whole em.
pub fn text_width(text: &str, size: f64, weight: Weight) -> f64 {
    let (wide, narrow) = text.chars().fold((0u32, 0u32), |(wide, narrow), c| {
        if is_wide(c) {
            (wide + 1, narrow)
        } else {
            (wide, narrow + 1)
        }
    });
    let em = match weight {
        Weight::Regular => EM_REGULAR,
        Weight::Bold => EM_BOLD,
    };
    (f64::from(wide) * EM_WIDE + f64::from(narrow) * em) * size
}
