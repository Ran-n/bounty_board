/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:15.166981
+ Revised: 	2026/12/21 09:00:32.164135
*/

//! Every control in every state, on pages only the UI tests can open: how it answers the mouse and the keyboard,
//! and how it looks in both lights, at the least width and in the longest language.

#![cfg(windows)]

#[path = "gallery/additions.rs"]
mod additions;
#[path = "gallery/addresses.rs"]
mod addresses;
#[path = "gallery/buttons.rs"]
mod buttons;
#[path = "gallery/choices.rs"]
mod choices;
#[path = "gallery/content.rs"]
mod content;
#[path = "gallery/edges.rs"]
mod edges;
#[path = "gallery/fields.rs"]
mod fields;
#[path = "gallery/filters.rs"]
mod filters;
#[path = "gallery/frame.rs"]
mod frame;
#[path = "gallery/keyboard.rs"]
mod keyboard;
#[path = "gallery/pictures.rs"]
mod pictures;
#[path = "gallery/selecting.rs"]
mod selecting;
#[path = "gallery/typing.rs"]
mod typing;
