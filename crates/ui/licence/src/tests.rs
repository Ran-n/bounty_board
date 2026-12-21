/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:11.983743
+ Revised: 	2026/12/20 15:58:11.983743
*/

//! The licence screen on an in-memory Clavren: what it does in gpui's own test application, where a test can ask the
//! entity; what is drawn, clicked and typed on a real window, which `page` serves and `rendered` tests.

mod made_up;
#[cfg(windows)]
mod page;
#[cfg(windows)]
mod rendered;
mod screen;
