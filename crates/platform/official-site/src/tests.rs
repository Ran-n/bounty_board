/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:17.314030
+ Revised: 	2026/12/15 18:57:23.099115
*/

//! The ported Python tests of the official site and the ticket pages (`tests/adapters/official_site/*`,
//! `tests/adapters/test_html_text.py`, `test_ticket_pages.py`, `test_ticket_pages_resilience.py`), case by case,
//! against a local stand-in for each site, and the goldens that hold the parsers to the Python app's output.

mod barrier;
mod fixtures;
mod goldens;
mod html_text;
mod json_reader;
mod links_and_prizes;
mod live_site;
mod logged;
mod offer_lines;
mod page_window;
mod parser;
mod products;
mod server;
mod source;
mod ticket_pages;
mod ticket_pages_resilience;
