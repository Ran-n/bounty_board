/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:53:45.554283
+ Revised: 	2026/12/20 01:53:45.554283
*/

//! Undo and redo. Letters typed one after another are one step. A masked field keeps none: its earlier text would
//! stay in memory after it was cleared.

use super::{LineEdit, Mask};

/// Steps kept.
const KEPT: usize = 200;

/// Whether an edit is one more letter typed at the caret, or anything else.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Typing {
    Goes,
    #[default]
    Ends,
}

#[derive(Default)]
pub(super) struct History {
    undo: Vec<Kept>,
    redo: Vec<Kept>,
    /// The last edit was typing that nothing has broken off yet.
    typing: Typing,
}

struct Kept {
    text: String,
    anchor: usize,
    caret: usize,
}

impl History {
    /// The next letter typed starts a step of its own.
    pub(super) fn end_typing(&mut self) {
        self.typing = Typing::Ends;
    }
}

impl LineEdit {
    /// Keep the text as it is, before an edit.
    pub(super) fn remember(&mut self, typing: Typing) {
        let goes_on = typing == Typing::Goes && self.history.typing == Typing::Goes;
        self.history.typing = typing;
        self.history.redo.clear();
        if goes_on || self.mask != Mask::Plain {
            return;
        }
        if self.history.undo.len() == KEPT {
            self.history.undo.remove(0);
        }
        let now = self.kept();
        self.history.undo.push(now);
    }

    pub fn undo(&mut self) {
        if let Some(before) = self.history.undo.pop() {
            let now = self.kept();
            self.history.redo.push(now);
            self.put_back(before);
        }
    }

    pub fn redo(&mut self) {
        if let Some(after) = self.history.redo.pop() {
            let now = self.kept();
            self.history.undo.push(now);
            self.put_back(after);
        }
    }

    fn kept(&self) -> Kept {
        Kept {
            text: self.text.clone(),
            anchor: self.anchor,
            caret: self.caret,
        }
    }

    fn put_back(&mut self, kept: Kept) {
        (self.text, self.anchor, self.caret) = (kept.text, kept.anchor, kept.caret);
        self.marked = None;
        self.history.end_typing();
    }
}
