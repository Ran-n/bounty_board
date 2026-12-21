/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:34.373203
+ Revised: 	2026/12/21 03:12:51.690816
*/

//! The Stores tab on made-up store events (`made_up`): in gpui's own test application, where a test asks the tab what it
//! shows (`support`), and drawn, clicked and typed in on a real window, which `pages` serves and `rendered` tests.

#[cfg(windows)]
mod clicked;
mod details;
#[cfg(windows)]
mod layout;
mod listing;
#[cfg(windows)]
mod looks;
mod made_up;
#[cfg(windows)]
mod pages;
mod radius;
mod refused;
mod registered;
mod remembered;
#[cfg(windows)]
mod rendered;
mod store_page;
mod support;
mod types;
