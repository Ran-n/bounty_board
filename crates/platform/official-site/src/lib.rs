/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.010207
+ Revised: 	2026/12/20 01:11:44.965710
*/

//! The official One Piece Card Game site (`scraper`): event pages, Regionals, prizes and products, and the
//! organizers' ticket pages the site links to.

pub mod html_text;
mod json_reader;
mod offers;
pub mod parser;
pub mod product_page;
pub mod products;
mod python_json;
pub mod source;
pub mod ticket_pages;
pub mod urls;

#[cfg(test)]
mod tests;

pub use offers::offer_lines;
pub use source::{OfficialSite, SiteClient};
pub use ticket_pages::{Browser, BrowserError, HttpTicketPages};
