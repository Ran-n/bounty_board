/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:50:33.633532
+ Revised: 	2026/12/20 14:50:33.633532
*/

//! The All events tab on made-up event pages: in gpui's own test application, where a test can ask the view (`listing`),
//! and drawn, clicked and typed in on a real window, which `pages` serves and `rendered` tests.

mod listing;
mod made_up;
#[cfg(windows)]
mod pages;
#[cfg(windows)]
mod rendered;
