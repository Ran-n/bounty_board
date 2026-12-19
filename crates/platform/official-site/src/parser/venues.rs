/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:13.708077
+ Revised: 	2026/12/15 15:20:13.708077
*/

//! Pages without listed events: their venues (a `Location` block or lines), their date, the one event per venue
//! they give, and how many venues any page names.

use super::listed::REGISTRATION_LINK;
use super::{ends_before, field, fields, one_line};
use crate::html_text::{compiled, splitlines, text_of, unescape, visible_text};
use crate::urls::urljoin;
use bounty_board_core::dates::parse_date_range;
use bounty_board_core::events::Regional;
use bounty_board_core::text::{casefold, single_spaced, strip};
use bounty_board_events::world_regions::region_of;
use regex::Regex;
use std::sync::LazyLock;

static TICKET_LINK: LazyLock<Regex> = LazyLock::new(|| {
    compiled(r#"(?si)href="([^"]+)"[^>]*>\s*(?:<span>\s*)?(?:Tournament\s+)?Tickets?\s*<"#)
});
static PAGE_TITLE: LazyLock<Regex> = LazyLock::new(|| compiled(r"(?s)<h2[^>]*>(.*?)</h2>"));
/// A heading and what follows it, up to the next heading (Python's `(?=<h[1-4]\b|$)`, found by hand).
static DETAIL_HEADING: LazyLock<Regex> = LazyLock::new(|| compiled(r"(?s)<h4[^>]*>(.*?)</h4>"));
static NEXT_HEADING: LazyLock<Regex> = LazyLock::new(|| compiled(r"<h[1-4]\b"));
static SUBHEADING: LazyLock<Regex> = LazyLock::new(|| compiled(r"<h[5-6]\b"));
static ITEM: LazyLock<Regex> = LazyLock::new(|| compiled(r"(?s)<li[^>]*>(.*?)</li>"));
static VENUE_LABEL: LazyLock<Regex> = LazyLock::new(|| compiled(r"\bVenue:"));
static BOOTH: LazyLock<Regex> = LazyLock::new(|| compiled(r"(?i)^booth\b"));
/// The "NEW!" a venue list puts after a venue just added ("Official Shop Gurnee IL NEW!").
static NEW_BADGE: LazyLock<Regex> = LazyLock::new(|| compiled(r"\s+NEW!?$"));
/// Pages for events held at any store say where to search for one instead of giving a venue.
static STORE_SEARCH: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"(?i)\b(?:local|participating) stores?\b|\bTCG\+"));

const LOCATION_HEADINGS: [&str; 4] = ["location", "locations", "venue", "venues"];
const DATE_HEADINGS: [&str; 3] = ["date", "dates", "period"];

/// How many venues a page names, counted without parsing its events: what `parse_regionals` should find.
pub fn venue_count(page: &str) -> usize {
    // Every "Venue:" counts, wherever it sits: a layout that runs two venues into one line must not hide one.
    let listed = VENUE_LABEL.find_iter(&visible_text(page)).count();
    listed.max(parse_page_locations(page).len())
}

/// The venues a page without listed events gives, each as one comma-separated address.
pub fn parse_page_locations(page: &str) -> Vec<String> {
    let found = match detail(page, &LOCATION_HEADINGS) {
        Some(block) => block_venues(before_subheading(block)),
        None => line_venues(&visible_text(page)),
    };
    found
        .into_iter()
        .filter(|venue| !venue.is_empty())
        .collect()
}

fn block_venues(block: &str) -> Vec<String> {
    let items: Vec<&str> = ITEM
        .captures_iter(block)
        .filter_map(|item| item.get(1).map(|m| m.as_str()))
        .collect();
    let address_of = |fragment: &str| {
        let text = text_of(fragment);
        address(&splitlines(&text))
    };
    if items.len() > 1 {
        items.into_iter().map(address_of).collect()
    } else {
        vec![address_of(block)]
    }
}

fn line_venues(text: &str) -> Vec<String> {
    let lines = splitlines(text);
    let located: Vec<String> = fields(&lines, "Location")
        .iter()
        .map(|line| address(&[line]))
        .collect();
    if !located.is_empty() {
        return located;
    }
    let venue = field(&lines, "Venue").unwrap_or_default();
    let street = field(&lines, "Address").unwrap_or_default();
    vec![address(&[&venue, &street])]
}

/// The date a page without listed events gives; `""` when it doesn't say.
pub fn parse_page_date(page: &str) -> String {
    if let Some(block) = detail(page, &DATE_HEADINGS) {
        let text = text_of(block);
        let lines = splitlines(&text);
        // A "Period" block may name its stages before each date ("Store Qualifier", "August 8, 2026").
        return lines
            .iter()
            .find(|line| parse_date_range(line).is_some())
            .map_or_else(
                || single_spaced(&lines.join(" ")),
                |line| (*line).to_owned(),
            );
    }
    field(&splitlines(&visible_text(page)), "Date").unwrap_or_default()
}

/// One event per venue of a page without listed events, organised by the page itself.
pub(super) fn page_venue_events(page: &str, page_url: &str) -> Vec<Regional> {
    let date = parse_page_date(page);
    if date.is_empty() {
        return Vec::new();
    }
    let organizer = PAGE_TITLE
        .captures(page)
        .map_or_else(|| page_url.to_owned(), |title| one_line(&title[1]));
    let link = TICKET_LINK
        .captures(page)
        .or_else(|| REGISTRATION_LINK.captures(page))
        .map_or_else(
            || page_url.to_owned(),
            |link| urljoin(page_url, &unescape(&link[1])),
        );
    parse_page_locations(page)
        .into_iter()
        .map(|venue| Regional {
            page_url: page_url.to_owned(),
            region: region_of(&venue).to_owned(),
            organizer: organizer.clone(),
            date_text: date.clone(),
            venue,
            link: link.clone(),
            registration_note: String::new(),
        })
        .collect()
}

/// The content under the first `<h4>` whose text is one of `headings`, up to the next heading.
fn detail<'a>(page: &'a str, headings: &[&str]) -> Option<&'a str> {
    let mut from = 0;
    while let Some(found) = DETAIL_HEADING.captures_at(page, from) {
        let (heading, body_start) = (found.get(1)?.as_str(), found.get(0)?.end());
        let body_end = ends_before(page, body_start, &NEXT_HEADING);
        let body = &page[body_start..body_end];
        if headings.contains(&casefold(&one_line(heading)).as_str()) {
            return Some(body);
        }
        from = body_end;
    }
    None
}

/// A block up to its first `<h5>` or `<h6>`.
fn before_subheading(block: &str) -> &str {
    SUBHEADING
        .find(block)
        .map_or(block, |sub| &block[..sub.start()])
}

/// One venue from its address lines: labels and booth numbers dropped, " - " read as a separator; `""` for a
/// page that sends the reader to search for a store.
fn address(lines: &[&str]) -> String {
    let lines: Vec<&str> = lines
        .iter()
        .map(|line| strip(line.strip_prefix("Venue:").unwrap_or(line)))
        .collect();
    if lines.iter().any(|line| STORE_SEARCH.is_match(line)) {
        return String::new();
    }
    let parts: Vec<String> = lines
        .iter()
        .filter(|line| !BOOTH.is_match(line))
        .map(|line| NEW_BADGE.replace_all(line, "").into_owned())
        .flat_map(|line| {
            line.split(" - ")
                .map(|part| strip(part).to_owned())
                .collect::<Vec<_>>()
        })
        .filter(|part| !part.is_empty())
        .collect();
    parts.join(", ")
}
