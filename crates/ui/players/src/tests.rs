/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:36.419387
+ Revised: 	2026/12/20 17:14:08.254130
*/

//! The Players tab on made-up players: the real use cases over a database in memory, with a made-up TCG+, window,
//! credential store, mail and Telegram. `cards`, `fields`, `alerts_row`, `sign_in`, `sign_in_window`,
//! `sign_in_deleted`, `token` and `rules` ask the tab in gpui's own test application. `clicked`, `clicked_account`, `countries`, `layout` and `looks`
//! click, type in and look at it on a real window, which `pages` serves.

mod alerts_row;
mod cards;
#[cfg(windows)]
mod clicked;
#[cfg(windows)]
mod clicked_account;
#[cfg(windows)]
mod countries;
mod desk;
mod fields;
mod guarded;
#[cfg(windows)]
mod layout;
#[cfg(windows)]
mod looks;
#[cfg(windows)]
mod pages;
mod rules;
mod sign_in;
mod sign_in_deleted;
mod sign_in_window;
mod token;
mod world;
