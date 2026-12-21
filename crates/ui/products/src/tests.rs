/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:32:15.468755
+ Revised: 	2026/12/20 16:31:48.476240
*/

//! The Products tab on made-up products: in gpui's own test application, where a test can ask the view (`listing`,
//! `page`, `pictures`), and drawn, clicked and typed in on a real window, which `pages` serves and `rendered`,
//! `rendered_pictures` and `looks` test.

mod demo;
mod listing;
#[cfg(windows)]
mod looks;
mod made_up;
mod page;
#[cfg(windows)]
mod pages;
mod pictures;
#[cfg(windows)]
mod rendered;
mod rendered_pictures;
mod support;
