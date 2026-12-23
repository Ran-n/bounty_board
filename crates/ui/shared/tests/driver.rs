/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.492655
+ Revised: 	2026/12/20 02:48:23.368701
*/

//! What every UI test stands on, proven on a cloaked window: posted clicks, typing and wheel turns reach gpui's
//! elements, each confirmed by what the page says of itself, not by pixels; and the window ends when its test does.

#![cfg(windows)]

#[path = "driver/input.rs"]
mod input;
#[path = "driver/probe.rs"]
mod probe;
#[path = "driver/window.rs"]
mod window;
