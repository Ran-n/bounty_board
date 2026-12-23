/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:09.952819
+ Revised: 	2026/12/21 06:14:56.883246
*/

//! The Tournaments tab on made-up tournaments: in gpui's own test application, where a test can ask the view (`card`,
//! `export`, `going`, `listing`, `loading`, `prize_lookups`, `remembered`), and drawn, clicked and typed in on a real
//! window, which `pages` serves and `rendered`, `clicked` and `pictures` test.

mod card;
#[cfg(windows)]
mod clicked;
mod export;
mod fake;
mod going;
mod listing;
mod loading;
mod made_up;
mod opened;
#[cfg(windows)]
mod pages;
#[cfg(windows)]
mod pictures;
mod prize_lookups;
mod remembered;
#[cfg(windows)]
mod rendered;
#[cfg(windows)]
mod shown;
