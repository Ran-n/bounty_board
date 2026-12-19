/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:08.856333
+ Revised: 	2026/12/15 15:20:08.856333
*/

//! The events list's cards, and the tournaments a page lists in `<h5>` blocks under region headings.

use super::{EVENTS_URL, field, one_line};
use crate::html_text::{compiled, splitlines, text_of, unescape};
use crate::urls::urljoin;
use bounty_board_core::events::{EventPage, Regional};
use bounty_board_core::text::{casefold, strip};
use bounty_board_events::registration::find_registration_note;
use bounty_board_settings::KNOWN_REGIONS;
use regex::Regex;
use std::sync::LazyLock;

static CARD: LazyLock<Regex> =
    LazyLock::new(|| compiled(r#"(?s)<a\s+href="([^"]+)"\s+class="linkCard"[^>]*>(.*?)</a>"#));
pub(super) static H4: LazyLock<Regex> = LazyLock::new(|| compiled(r"(?s)<h4[^>]*>(.*?)</h4>"));
static PERIOD: LazyLock<Regex> =
    LazyLock::new(|| compiled(r#"(?s)class="linkCardDate"[^>]*>(.*?)</p>"#));
static KIND: LazyLock<Regex> = LazyLock::new(|| compiled(r#"(?s)<span class="type">(.*?)</span>"#));
pub(super) static REGISTRATION_LINK: LazyLock<Regex> =
    LazyLock::new(|| compiled(r#"(?s)href="([^"]+)"[^>]*>\s*Registration\s*<"#));
static H5: LazyLock<Regex> = LazyLock::new(|| compiled("<h5>"));
/// A bold name opening an event block (Python's `<(strong|b)\b[^>]*>(.*?)</\1>`, the two tags spelt out).
static LEAD_NAME: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"(?s)^\s*(?:<strong\b[^>]*>(.*?)</strong>|<b\b[^>]*>(.*?)</b>)"));
/// What an Archive block adds to a region heading: "North America 【Ended】".
static ENDED_MARK: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"(?i)\s*[【\[(]\s*ended\s*[】\])]\s*$"));
static LABELLED: LazyLock<Regex> = LazyLock::new(|| compiled(r"^[A-Za-z][\w ]{0,30}:"));
static LINK_WORDS: LazyLock<Regex> = LazyLock::new(|| compiled(r"(?i)\b(?:registration|link)\b"));

/// The cards of the events list, each URL once (the last card of a URL wins, in the place of its first).
pub fn parse_event_pages(page: &str) -> Vec<EventPage> {
    let mut pages: Vec<EventPage> = Vec::new();
    for card in CARD.captures_iter(page) {
        let url = urljoin(EVENTS_URL, &unescape(&card[1]));
        let block = &card[2];
        let found = EventPage {
            title: H4
                .captures(block)
                .map_or_else(|| url.clone(), |title| text_of(&title[1])),
            kind: KIND
                .captures_iter(block)
                .map(|kind| text_of(&kind[1]))
                .collect::<Vec<_>>()
                .join(", "),
            period: PERIOD.captures(block).map_or_else(String::new, |period| {
                let text = text_of(&period[1]);
                strip(text.strip_prefix("Event Period:").unwrap_or(&text)).to_owned()
            }),
            url,
        };
        match pages.iter_mut().find(|known| known.url == found.url) {
            Some(known) => *known = found,
            None => pages.push(found),
        }
    }
    pages
}

/// Pages that may list tournaments with venues: tagged "Tournament", or a Regionals page.
pub fn is_tournament_page(page: &EventPage) -> bool {
    casefold(&page.kind).contains("tournament") || casefold(&page.url).contains("regional")
}

/// The region headings of a page so far: where each starts, and its name.
type Regions = Vec<(usize, String)>;

pub(super) fn listed_regionals(page: &str, page_url: &str) -> Vec<Regional> {
    let mut regions: Regions = H4
        .captures_iter(page)
        .filter_map(|heading| {
            let name = one_line(&heading[1]);
            let start = heading.get(0).map_or(0, |whole| whole.start());
            KNOWN_REGIONS
                .contains(&name.as_str())
                .then_some((start, name))
        })
        .collect();
    let starts: Vec<usize> = H5.find_iter(page).map(|found| found.end()).collect();
    let ends = starts.iter().skip(1).copied().chain([page.len()]);
    let mut regionals = Vec::new();
    for (start, end) in starts.iter().copied().zip(ends) {
        let block = Block::read(&page[start..end]);
        match block.regional(page_url, &regions, start) {
            Some(regional) => regionals.push(regional),
            None => regions.push((start, block.name)),
        }
    }
    regionals
}

/// One `<h5>` block: its name and what follows the heading.
struct Block<'a> {
    name: String,
    body: &'a str,
}

impl<'a> Block<'a> {
    fn read(text: &'a str) -> Self {
        let (heading, body) = text.split_once("</h5>").unwrap_or((text, ""));
        let name = ENDED_MARK
            .replace_all(&text_of(heading).replace('\n', " "), "")
            .into_owned();
        match LEAD_NAME.captures(body) {
            Some(lead) => {
                let bold = lead
                    .get(1)
                    .or_else(|| lead.get(2))
                    .map_or("", |m| m.as_str());
                let after = lead.get(0).map_or(0, |whole| whole.end());
                Self {
                    name: one_line(bold),
                    body: &body[after..],
                }
            }
            None => Self { name, body },
        }
    }

    /// The tournament the block describes; `None` when it has no date (a region heading).
    fn regional(&self, page_url: &str, regions: &Regions, start: usize) -> Option<Regional> {
        // Each event sits in its own container; anything after it belongs to the next block.
        let container = self.body.split("</div>").next().unwrap_or(self.body);
        let text = text_of(container);
        let lines = splitlines(&text);
        let date = field(&lines, "Date")?;
        let venue = field(&lines, "Venue")
            .filter(|venue| !venue.is_empty())
            .unwrap_or_else(|| unlabelled_venue(&lines));
        let link = REGISTRATION_LINK.captures(self.body).map_or_else(
            || page_url.to_owned(),
            |link| urljoin(page_url, &unescape(&link[1])),
        );
        let before = venue.split("Link:").next().unwrap_or(&venue);
        Some(Regional {
            page_url: page_url.to_owned(),
            region: region_before(regions, start),
            organizer: self.name.clone(),
            date_text: date,
            venue: strip(before).trim_end_matches('.').to_owned(),
            link,
            registration_note: find_registration_note(&lines),
        })
    }
}

/// The last region heading before `start` (the latest position; among equal ones the greatest name).
fn region_before(regions: &Regions, start: usize) -> String {
    regions
        .iter()
        .filter(|(at, _)| *at < start)
        .max()
        .map(|(_, name)| name.clone())
        .unwrap_or_default()
}

/// The address an Archive block puts on the line after the date, without a "Venue:" label; empty when the line
/// after the date is labelled, a note or a link.
fn unlabelled_venue(lines: &[&str]) -> String {
    let stripped: Vec<&str> = lines.iter().map(|line| strip(line)).collect();
    let after = stripped
        .iter()
        .position(|line| line.starts_with("Date:"))
        .map_or(stripped.len(), |at| at + 1);
    let line = stripped.get(after).copied().unwrap_or("");
    if line.is_empty()
        || LABELLED.is_match(line)
        || line.starts_with('*')
        || LINK_WORDS.is_match(line)
    {
        return String::new();
    }
    line.to_owned()
}
