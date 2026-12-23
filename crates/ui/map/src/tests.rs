/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:21.593769
+ Revised: 	2026/12/23 17:52:37.738402
*/

//! The Map tab on made-up tournaments, store events and tiles: in gpui's own test application, where a test can ask
//! the view (`pins`, `camera`, `panel`, `prize_lookups`, `stores`, `home`, `remembered`, `failures`); and drawn and
//! clicked on a real window, which `pages` serves and `rendered`, `gestures` and `looks` test.

mod camera;
mod demo;
mod failures;
mod from_model;
#[cfg(windows)]
mod gestures;
mod home;
#[cfg(windows)]
mod keys;
mod looks;
mod made_up;
mod made_up_tiles;
mod model_world;
#[cfg(windows)]
mod pages;
mod panel;
mod pins;
mod prize_lookups;
mod remembered;
#[cfg(windows)]
mod rendered;
mod stores;
mod support;
