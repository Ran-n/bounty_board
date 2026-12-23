/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 12:54:42.122611
+ Revised: 	2026/12/20 13:05:18.734637
*/

//! What is selected of a text that can be read but not changed, so a part of it can be copied. It draws nothing and
//! knows no window. Offsets are byte offsets on a grapheme's edge, as in [`crate::line_edit`].

use crate::line_edit::{Selecting, Step, edge, reached, word_at};
use std::ops::Range;

/// A text, of one line or several, and the part of it selected.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    text: String,
    /// The end that stays while the selection is extended.
    anchor: usize,
    caret: usize,
}

impl Selection {
    /// Of `text` from now on. Another text than before has nothing selected.
    pub fn show(&mut self, text: &str) {
        if self.text != text {
            *self = Self {
                text: text.to_owned(),
                ..Self::default()
            };
        }
    }

    /// The part selected, empty when none is.
    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    /// The selected text, for the clipboard.
    pub fn copied(&self) -> Option<&str> {
        let range = self.range();
        (!range.is_empty()).then(|| &self.text[range])
    }

    /// The pointer went to `offset`: with the button held or Shift the selection goes there with it, else one starts.
    pub fn place(&mut self, offset: usize, selecting: Selecting) {
        self.caret = edge(&self.text, offset);
        if selecting == Selecting::Moves {
            self.anchor = self.caret;
        }
    }

    /// Take the end that moves along by `step`.
    pub fn extend(&mut self, step: Step) {
        self.caret = reached(&self.text, self.caret, step);
    }

    /// Select the word, or the run of spaces, at `offset`.
    pub fn select_word(&mut self, offset: usize) {
        if let Some(word) = word_at(&self.text, offset) {
            (self.anchor, self.caret) = (word.start, word.end);
        }
    }

    pub fn select_all(&mut self) {
        (self.anchor, self.caret) = (0, self.text.len());
    }
}
