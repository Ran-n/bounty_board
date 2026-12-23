/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:53:45.620457
+ Revised: 	2026/12/20 13:05:18.701845
*/

//! Where the keys and the pointer take the caret.

use super::LineEdit;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/// How far a key reaches: one grapheme, one word, or to the end of the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Grapheme,
    Word,
    Line,
}

/// A move of the caret, or what a delete takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Back(Reach),
    Forward(Reach),
}

/// Whether a move takes the selection with it (Shift held, or the pointer dragged).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selecting {
    Moves,
    Extends,
}

impl LineEdit {
    /// Move the caret. A plain step by a letter from a selection goes to the selection's end on that side.
    pub fn step(&mut self, step: Step, selecting: Selecting) {
        let selection = self.selection();
        let leaves = selecting == Selecting::Moves && !selection.is_empty();
        let to = match step {
            Step::Back(Reach::Grapheme) if leaves => selection.start,
            Step::Forward(Reach::Grapheme) if leaves => selection.end,
            _ => self.after(step),
        };
        self.place(to, selecting);
    }

    /// Put the caret at `offset`.
    pub fn place(&mut self, offset: usize, selecting: Selecting) {
        self.caret = self.edge(offset);
        if selecting == Selecting::Moves {
            self.anchor = self.caret;
        }
        self.history.end_typing();
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.place(self.text.len(), Selecting::Extends);
    }

    /// Select the word (or the run of spaces) at `offset`; a masked field, which must not tell where its words
    /// end, is selected whole.
    pub fn select_word(&mut self, offset: usize) {
        if self.mask == super::Mask::Bullets {
            self.select_all();
            return;
        }
        if let Some(word) = word_at(&self.text, offset) {
            self.anchor = word.start;
            self.place(word.end, Selecting::Extends);
        }
    }

    /// Where `step` takes the caret.
    pub(super) fn after(&self, step: Step) -> usize {
        let masked = self.mask == super::Mask::Bullets;
        let step = match step {
            Step::Back(Reach::Word) if masked => Step::Back(Reach::Line),
            Step::Forward(Reach::Word) if masked => Step::Forward(Reach::Line),
            other => other,
        };
        reached(&self.text, self.caret, step)
    }

    /// The edge of the grapheme `offset` is in, at or before it.
    pub(super) fn edge(&self, offset: usize) -> usize {
        edge(&self.text, offset)
    }

    /// The first grapheme's edge at or after `offset`.
    pub(super) fn edge_after(&self, offset: usize) -> usize {
        edges(&self.text)
            .find(|at| *at >= offset)
            .unwrap_or(self.text.len())
    }
}

/// Where `step` takes a caret that is at `caret` in `text`.
pub(crate) fn reached(text: &str, caret: usize, step: Step) -> usize {
    let (before, after) = text.split_at(caret);
    match step {
        Step::Back(Reach::Grapheme) => before
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(at, _)| at),
        Step::Forward(Reach::Grapheme) => {
            let next = after.graphemes(true).next().map_or(0, str::len);
            caret + next
        }
        Step::Back(Reach::Word) => starts(before).last().unwrap_or(0),
        Step::Forward(Reach::Word) => {
            let start = starts(text).find(|start| *start > caret);
            start.unwrap_or(text.len())
        }
        Step::Back(Reach::Line) => 0,
        Step::Forward(Reach::Line) => text.len(),
    }
}

/// The word of `text` (or the run of spaces) that `offset` is in; `None` in no text.
pub(crate) fn word_at(text: &str, offset: usize) -> Option<Range<usize>> {
    let words = text.split_word_bound_indices();
    let at = words.take_while(|(start, _)| *start <= offset).last();
    at.map(|(start, word)| start..start + word.len())
}

/// The edge of the grapheme of `text` that `offset` is in, at or before it.
pub(crate) fn edge(text: &str, offset: usize) -> usize {
    edges(text)
        .take_while(|at| *at <= offset)
        .last()
        .unwrap_or(0)
}

fn edges(text: &str) -> impl Iterator<Item = usize> {
    let starts = text.grapheme_indices(true).map(|(at, _)| at);
    starts.chain([text.len()])
}

/// Where the words of `text` start, punctuation counting as words.
fn starts(text: &str) -> impl Iterator<Item = usize> {
    text.split_word_bound_indices()
        .filter(|(_, word)| !word.trim().is_empty())
        .map(|(at, _)| at)
}
