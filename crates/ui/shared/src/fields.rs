/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:12.185291
+ Revised: 	2026/12/21 09:00:30.746506
*/

//! Text fields. A view holds a [`TextInput`] per field (the text being typed) and draws it with a [`TextField`]
//! (its label, hint, icon, error), worded as it draws. [`SavingField`] is one that saves itself when it is left or
//! Enter is pressed, for settings and players.

mod element;
mod input;
mod keys;
mod saving;
mod text_field;

pub use input::{InputEvent, TextInput, Writing, finish_editing};
pub(crate) use keys::{Command, command};
pub use saving::{Outcome, SavingField, Wording, whole_number};
pub use text_field::{TextField, search_field};
