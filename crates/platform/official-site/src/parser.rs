/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:07.452906
+ Revised: 	2026/12/15 15:20:07.452906
*/

//! HTML parsing for the official site (en.onepiece-cardgame.com), with the Python app's patterns.
//!
//! There is no API; the pages are static and server-rendered. They are read with regular expressions, as the
//! Python app reads them, not as a document tree: the goldens hold every saved page and many broken fragments to
//! the Python output, which a tree parser repairing the markup would not give.
//!
//! - /events/: each event is `<a href=... class="linkCard">` with `<h4>` title, `<span class="type">` kinds and
//!   `<p class="linkCardDate">` period.
//! - Tournament pages (Regionals, Treasure Cup, Extra Grand Battle, Finals): a run of `<h5>` blocks. An `<h5>`
//!   followed by `Date:` is one event whose heading is the organizer (or, when a `<strong>` name follows it in
//!   bold, as on the Finals pages' "[Season 1]" headings, that name); any other `<h5>` is a region header (North
//!   America, Europe, ...). `<h4>` headings naming a known region are region headers too. The venue is its
//!   `Venue:` line; ended events moved to an "Archive" block drop that label and give the address on the line
//!   after the date, under a region header marked "【Ended】" (left out of the region).
//! - Pages without such blocks (conventions, BANDAI CARD GAMES Fest, Official Shop qualifiers) give their venues
//!   as a `Location` / `Venue` `<h4>` block (one address line per `<br>`, or one venue per `<li>`; "Booth:" lines
//!   dropped) next to a `Date` / `Period` one, or as `Date:` / `Venue:` / `Address:` / `Location:` lines. Each
//!   venue is one event, organised by the page itself (its `<h2>` title), in the region its address's country
//!   belongs to.
//! - Every venue a page names should become an event. [`venue_count`] counts them independently of the event
//!   parsing, so a layout the parser doesn't know shows up as missed venues instead of passing silently.
//! - Regionals prizes: the `<h3>Prize</h3>` section, one `<h4>` placing followed by a `<ul>` of items each.
//!   `<h4>` captions without a list (card images further down) are not tiers: they are picture captions, each
//!   followed by its images ([`parse_prize_pictures`]).

mod listed;
mod prizes;
mod venues;

pub use listed::{is_tournament_page, parse_event_pages};
pub use prizes::{parse_prize_pictures, parse_prizes};
pub use venues::{parse_page_date, parse_page_locations, venue_count};

use crate::html_text::text_of;
use bounty_board_core::events::Regional;
use bounty_board_core::text::single_spaced;
use regex::Regex;

pub const BASE_URL: &str = "https://en.onepiece-cardgame.com";
pub const EVENTS_URL: &str = "https://en.onepiece-cardgame.com/events/";

/// The events a tournament page lists; a page without listed events gives one per venue it names.
pub fn parse_regionals(page: &str, page_url: &str) -> Vec<Regional> {
    let listed = listed::listed_regionals(page, page_url);
    if listed.is_empty() {
        venues::page_venue_events(page, page_url)
    } else {
        listed
    }
}

/// A fragment as one line of text.
fn one_line(fragment: &str) -> String {
    single_spaced(&text_of(fragment))
}

/// What the first `label:` line says, without the label; `None` when no line has it.
fn field(lines: &[&str], label: &str) -> Option<String> {
    fields(lines, label).into_iter().next()
}

/// What every `label:` line says, without the label.
fn fields(lines: &[&str], label: &str) -> Vec<String> {
    let prefix = format!("{label}:");
    lines
        .iter()
        .filter_map(|line| line.strip_prefix(&prefix))
        .map(|rest| bounty_board_core::text::strip(rest).to_owned())
        .collect()
}

/// Where a lazy `(.*?)` followed by `(?=next|$)` ends when it starts at `from`: at the first match of `next`, or
/// at the end of the page (before a last line break, as Python's `$`).
fn ends_before(page: &str, from: usize, next: &Regex) -> usize {
    let end = if page.ends_with('\n') && page.len() > from {
        page.len() - 1
    } else {
        page.len()
    };
    next.find_at(page, from)
        .map_or(end, |found| found.start().min(end))
}
