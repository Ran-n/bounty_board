/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:50.982999
+ Revised: 	2026/12/21 01:39:36.489356
*/

//! Tournaments from the official site: Regionals and the other event pages, prize tables and pictures, registration
//! openings, the calendar export, world regions and phone countries, and the `EventSource` port.

pub mod calendar;
pub mod phone_countries;
pub mod ports;
pub mod prize_pictures;
pub mod prizes;
pub mod registration;
pub mod tournament_list;
pub mod world_regions;

#[cfg(any(test, feature = "test-support"))]
pub mod testing;

#[cfg(test)]
mod tests;

pub use ports::{EventSource, EventStore, Events, PrizeStore, Prizes, RegionalsPage};
pub use prize_pictures::PrizePictures;
pub use prizes::{PrizeGallery, PrizePicture, PrizeTable, PrizeTier};
