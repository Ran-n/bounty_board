/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:26.644200
+ Revised: 	2026/12/21 04:18:09.683384
*/

//! The cards of store events and tournaments, and the panels they open: ported cases of `tests/ui/test_store_entry.py`,
//! `test_store_entry_arming.py`, `test_store_details.py`, `test_tournament_panels.py` and a few of their neighbours.
//! What they do is tested in gpui's own test application, on the real use cases over the model's fakes (`made_up`),
//! clicked where they were drawn (`shown`); how they look, on a real window (`rendered`).

mod answers;
mod arming;
mod asked;
mod cancelling;
#[cfg(windows)]
mod columns;
mod details;
mod details_reading;
mod entering;
mod going_kept;
mod keyboard;
#[cfg(windows)]
mod looks;
mod made_up;
#[cfg(windows)]
mod pages;
mod panels;
mod questions;
#[cfg(windows)]
mod rendered;
#[cfg(windows)]
mod rendered_tournament;
mod sending;
mod shown;
mod tab;
mod tournaments;
mod under_way;
mod weekly;

pub use shown::alone;
