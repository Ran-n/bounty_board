/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:12.427504
+ Revised: 	2026/12/20 13:05:19.049003
*/

//! What each key does in a field, as in any Windows text box.

use super::input::{InputEvent, TextInput};
use crate::clipboard;
use bounty_board_core::line_edit::{Reach, Selecting, Step};
use gpui::{Context, KeyDownEvent, Keystroke};

/// What a key asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Move(Step, Selecting),
    Delete(Step),
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
    Submit,
}

pub(crate) fn command(keystroke: &Keystroke) -> Option<Command> {
    let held = keystroke.modifiers;
    if held.alt || held.platform {
        return None; // AltGr types letters
    }
    let key = keystroke.key.as_str();
    let selecting = if held.shift {
        Selecting::Extends
    } else {
        Selecting::Moves
    };
    let reach = if held.control {
        Reach::Word
    } else {
        Reach::Grapheme
    };
    Some(match key {
        "left" => Command::Move(Step::Back(reach), selecting),
        "right" => Command::Move(Step::Forward(reach), selecting),
        "home" => Command::Move(Step::Back(Reach::Line), selecting),
        "end" => Command::Move(Step::Forward(Reach::Line), selecting),
        "backspace" => Command::Delete(Step::Back(reach)),
        "delete" if held.shift => Command::Cut,
        "delete" => Command::Delete(Step::Forward(reach)),
        "insert" if held.shift => Command::Paste,
        "insert" if held.control => Command::Copy,
        "enter" if !held.modified() => Command::Submit,
        _ if held.control => return shortcut(key, selecting),
        _ => return None,
    })
}

/// Ctrl and `key`; with Shift too, only Z is one.
fn shortcut(key: &str, selecting: Selecting) -> Option<Command> {
    Some(match (key, selecting) {
        ("z", Selecting::Extends) | ("y", Selecting::Moves) => Command::Redo,
        ("z", Selecting::Moves) => Command::Undo,
        ("a", Selecting::Moves) => Command::SelectAll,
        ("c", Selecting::Moves) => Command::Copy,
        ("x", Selecting::Moves) => Command::Cut,
        ("v", Selecting::Moves) => Command::Paste,
        _ => return None,
    })
}

impl TextInput {
    pub(super) fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let Some(command) = command(&event.keystroke) else {
            return;
        };
        cx.stop_propagation();
        match command {
            Command::Move(step, selecting) => self.edit(cx, |line| line.step(step, selecting)),
            Command::Delete(step) => self.edit(cx, |line| line.delete(step)),
            Command::SelectAll => self.edit(cx, |line| line.select_all()),
            Command::Undo => self.edit(cx, |line| line.undo()),
            Command::Redo => self.edit(cx, |line| line.redo()),
            Command::Copy => self.copy(cx),
            Command::Cut => self.cut(cx),
            Command::Paste => {
                if let Some(text) = clipboard::read(cx) {
                    self.edit(cx, |line| line.insert(&text));
                }
            }
            Command::Submit => cx.emit(InputEvent::Submitted),
        }
    }

    /// Copy the selection; nothing when there is none, or the text is a secret.
    fn copy(&self, cx: &mut Context<Self>) {
        if let Some(text) = self.line.copied() {
            clipboard::write(text.to_owned(), cx);
        }
    }

    fn cut(&mut self, cx: &mut Context<Self>) {
        if self.line.copied().is_some() {
            self.copy(cx);
            self.edit(cx, |line| line.insert(""));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Command, command};
    use bounty_board_core::line_edit::{Reach, Selecting, Step};
    use gpui::Keystroke;

    fn asked(keys: &str) -> Option<Command> {
        command(&Keystroke::parse(keys).expect("a key"))
    }

    #[test]
    fn unit_the_keys_do_what_they_do_in_any_text_box() {
        let moved = |step, selecting| Command::Move(step, selecting);
        let cases = [
            ("left", moved(Step::Back(Reach::Grapheme), Selecting::Moves)),
            (
                "ctrl-shift-right",
                moved(Step::Forward(Reach::Word), Selecting::Extends),
            ),
            (
                "shift-home",
                moved(Step::Back(Reach::Line), Selecting::Extends),
            ),
            ("end", moved(Step::Forward(Reach::Line), Selecting::Moves)),
            ("ctrl-backspace", Command::Delete(Step::Back(Reach::Word))),
            ("delete", Command::Delete(Step::Forward(Reach::Grapheme))),
            ("ctrl-a", Command::SelectAll),
            ("ctrl-c", Command::Copy),
            ("ctrl-insert", Command::Copy),
            ("ctrl-x", Command::Cut),
            ("shift-delete", Command::Cut),
            ("ctrl-v", Command::Paste),
            ("shift-insert", Command::Paste),
            ("ctrl-z", Command::Undo),
            ("ctrl-y", Command::Redo),
            ("ctrl-shift-z", Command::Redo),
            ("enter", Command::Submit),
        ];
        for (keys, expected) in cases {
            assert_eq!(asked(keys), Some(expected), "{keys}");
        }
    }

    #[test]
    fn unit_letters_tab_and_altgr_are_not_the_fields_commands() {
        for keys in [
            "a",
            "shift-a",
            "tab",
            "escape",
            "up",
            "ctrl-alt-e",
            "ctrl-k",
            "ctrl-enter",
        ] {
            assert_eq!(asked(keys), None, "{keys}");
        }
    }
}
