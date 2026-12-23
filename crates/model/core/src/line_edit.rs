/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:53:45.523060
+ Revised: 	2026/12/20 13:05:18.660696
*/

//! The text of a one-line field being edited: the caret and the selection, what each key does to them, undo, an
//! input method's composition, and a mask for secrets. It draws nothing and knows no window.
//!
//! Every offset is a byte offset into the text, on a grapheme's edge, so an accent or an emoji of several code
//! points is never cut. What is drawn ([`LineEdit::shown`]) and what Windows' text services are told is the text
//! itself, or for a masked field one bullet per grapheme: the secret reaches neither the screen's glyphs, an
//! input method nor the clipboard.

mod history;
mod mask;
mod moves;
mod utf16;

use history::{History, Typing};
use std::{borrow::Cow, ops::Range};

pub use mask::{BULLET, Mask};
pub use moves::{Reach, Selecting, Step};
pub(crate) use moves::{edge, reached, word_at};

/// A one-line text under edit.
#[derive(Default)]
pub struct LineEdit {
    text: String,
    /// The end of the selection that stays while it is extended.
    anchor: usize,
    caret: usize,
    /// What an input method is still composing.
    marked: Option<Range<usize>>,
    mask: Mask,
    history: History,
}

/// Never the text: it may be a password.
impl std::fmt::Debug for LineEdit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LineEdit")
            .field("length", &self.text.len())
            .field("anchor", &self.anchor)
            .field("caret", &self.caret)
            .field("mask", &self.mask)
            .finish_non_exhaustive()
    }
}

impl LineEdit {
    /// `text` (made one line) with the caret at its end.
    pub fn new(text: &str, mask: Mask) -> Self {
        let text = one_line(text, mask);
        let caret = text.len();
        Self {
            text,
            anchor: caret,
            caret,
            mask,
            ..Self::default()
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// What is drawn: the text, or its bullets.
    pub fn shown(&self) -> Cow<'_, str> {
        self.mask.shown(&self.text)
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    /// What is selected, empty at the caret when nothing is.
    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    /// Whether the selection was made leftwards, the caret at its start.
    pub fn is_reversed(&self) -> bool {
        self.caret < self.anchor
    }

    pub fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    pub fn mask(&self) -> Mask {
        self.mask
    }

    /// Show a masked field's text, or its bullets again. A field that isn't masked stays as it is.
    pub fn reveal(&mut self, mask: Mask) {
        if self.mask != Mask::Plain && mask != Mask::Plain {
            self.mask = mask;
        }
    }

    /// The selected text for the clipboard; none from a masked field.
    pub fn copied(&self) -> Option<&str> {
        let selection = self.selection();
        let allowed = self.mask == Mask::Plain && !selection.is_empty();
        allowed.then(|| &self.text[selection])
    }

    /// Put `text` in place of the selection (or of what is being composed), the caret after it.
    pub fn insert(&mut self, text: &str) {
        let over = self.marked.clone().unwrap_or_else(|| self.selection());
        self.replace(over, text);
    }

    /// Put `text` in place of `range`, the caret after it.
    pub fn replace(&mut self, range: Range<usize>, text: &str) {
        let typing = if range.is_empty() && range.start == self.caret {
            Typing::Goes
        } else {
            Typing::Ends
        };
        if self.marked.is_none() {
            self.remember(typing); // what is composed was kept when it began
        }
        self.swap_in(range, text);
        self.marked = None;
    }

    /// An input method's composition so far, in place of `range`: marked until it is committed.
    pub fn compose(&mut self, range: Range<usize>, text: &str) -> Range<usize> {
        if self.marked.is_none() {
            self.remember(Typing::Ends);
        }
        let composed = self.swap_in(range, text);
        self.marked = (!composed.is_empty()).then(|| composed.clone());
        composed
    }

    /// The composition stands as it is.
    pub fn unmark(&mut self) {
        self.marked = None;
    }

    /// Empty the field and put `text` in it, as one step of the history.
    pub fn set_text(&mut self, text: &str) {
        self.replace(0..self.text.len(), text);
        self.history.end_typing();
    }

    /// Delete the selection, or else up to where `step` would move the caret.
    pub fn delete(&mut self, step: Step) {
        let mut range = self.selection();
        if range.is_empty() {
            let reached = self.after(step);
            range = reached.min(self.caret)..reached.max(self.caret);
        }
        if !range.is_empty() {
            self.remember(Typing::Ends);
            self.swap_in(range, "");
            self.marked = None;
        }
    }

    /// Put `text` (made one line) over `range`; where it went comes back.
    fn swap_in(&mut self, range: Range<usize>, text: &str) -> Range<usize> {
        let text = one_line(text, self.mask);
        let start = self.edge(range.start.min(range.end));
        let end = self.edge(range.end.max(range.start));
        self.text.replace_range(start..end, &text);
        let written = start..start + text.len();
        // A typed accent can join the letter before it: the caret then goes after both.
        self.caret = self.edge_after(written.end);
        self.anchor = self.caret;
        written
    }
}

/// `text` on one line: line breaks become spaces (none in a secret, where one would be wrong), other control
/// characters go.
fn one_line(text: &str, mask: Mask) -> String {
    let text = text.trim_end_matches(['\r', '\n']).replace("\r\n", "\n");
    let spaced = text.chars().map(|c| match c {
        '\n' | '\r' | '\t' if mask == Mask::Plain => ' ',
        other => other,
    });
    spaced.filter(|c| !c.is_control()).collect()
}
