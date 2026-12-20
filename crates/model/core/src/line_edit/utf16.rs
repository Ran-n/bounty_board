/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:53:45.652767
+ Revised: 	2026/12/20 01:53:45.652767
*/

//! Windows' text services count in UTF-16 units of what is shown; the field in bytes of its text.

use super::LineEdit;
use std::ops::Range;

impl LineEdit {
    /// Where byte `offset` of the text is in what is shown.
    pub fn to_shown(&self, offset: usize) -> usize {
        self.mask.to_shown(&self.text, offset)
    }

    /// Where byte `offset` of what is shown is in the text.
    pub fn to_text(&self, offset: usize) -> usize {
        self.mask.to_text(&self.text, offset)
    }

    /// `range` of the text, in UTF-16 units of what is shown.
    pub fn to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        let shown = self.shown();
        let units = |offset: usize| shown[..self.to_shown(offset)].encode_utf16().count();
        units(range.start)..units(range.end)
    }

    /// UTF-16 units of what is shown, as a range of the text.
    pub fn from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        let shown = self.shown();
        let start = self.to_text(byte_of(&shown, range.start));
        let end = self.to_text(byte_of(&shown, range.end));
        start..end.max(start)
    }

    /// What is shown in `range` (UTF-16 units), and the range it really is.
    pub fn shown_in_utf16(&self, range: &Range<usize>) -> (String, Range<usize>) {
        let shown = self.shown();
        let start = byte_of(&shown, range.start);
        let end = byte_of(&shown, range.end).max(start);
        let units = |offset: usize| shown[..offset].encode_utf16().count();
        (shown[start..end].to_owned(), units(start)..units(end))
    }
}

/// The byte UTF-16 unit `units` of `text` starts at; the end when there are fewer.
fn byte_of(text: &str, units: usize) -> usize {
    let mut seen = 0;
    for (at, c) in text.char_indices() {
        if seen >= units {
            return at;
        }
        seen += c.len_utf16();
    }
    text.len()
}
