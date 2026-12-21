/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:46:38.851981
+ Revised: 	2026/12/21 01:46:38.851981
*/

//! The Alerts tab on a made-up log: in gpui's own test application, where a test can ask the view (`listing`,
//! `sending`), and drawn and clicked on a real window, which `pages` serves and `rendered` tests.

mod fake;
mod listing;
mod made_up;
mod opened;
#[cfg(windows)]
mod pages;
#[cfg(windows)]
mod rendered;
mod sending;
