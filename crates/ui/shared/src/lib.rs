/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.400641
+ Revised: 	2026/12/15 10:34:29.586911
*/

//! What every tab of Bounty Board draws with: the colour themes, for now. Controls, chips, inputs, icons, menus
//! and flags join it as the tabs are ported (docs/rust-rewrite.md, phase 3).

pub mod theme;

pub use theme::{Color, Palette, Role, Theme};
