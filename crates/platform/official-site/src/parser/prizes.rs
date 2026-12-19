/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:12.469090
+ Revised: 	2026/12/15 15:20:12.469090
*/

//! A Regionals page's prize section: the table of placings and their items, and the captioned pictures.

use super::{BASE_URL, ends_before, one_line};
use crate::html_text::{compiled, unescape};
use crate::urls::urljoin;
use bounty_board_events::prizes::{PrizeGallery, PrizePicture, PrizeTable, PrizeTier};
use regex::Regex;
use std::sync::LazyLock;

/// The section's heading; the section runs to the next `<h3>` (Python's `(?=<h3[^>]*>|$)`, found by hand).
static PRIZE_HEADING: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"(?is)<h3[^>]*>\s*Prizes?\s*</h3>"));
static NEXT_SECTION: LazyLock<Regex> = LazyLock::new(|| compiled(r"(?i)<h3[^>]*>"));
static H4_OPEN: LazyLock<Regex> = LazyLock::new(|| compiled(r"<h4[^>]*>"));
static H4_START: LazyLock<Regex> = LazyLock::new(|| compiled(r"<h4\b"));
/// What follows a tier's heading: its list, maybe inside a `<section>`.
static TIER_LIST: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"(?s)^\s*(?:<section[^>]*>\s*)?<ul[^>]*>(.*?)</ul>"));
static ITEM: LazyLock<Regex> = LazyLock::new(|| compiled(r"(?s)<li[^>]*>(.*?)</li>"));
static CAPTION_OR_IMAGE: LazyLock<Regex> =
    LazyLock::new(|| compiled(r#"(?s)<h4[^>]*>(.*?)</h4>|<img\b[^>]*?\bsrc="([^"]+)""#));

const CLOSE_H4: &str = "</h4>";

/// The prize section's content; `None` when the page has none.
fn prize_section(page: &str) -> Option<&str> {
    let heading = PRIZE_HEADING.find(page)?;
    let end = ends_before(page, heading.end(), &NEXT_SECTION);
    Some(&page[heading.end()..end])
}

/// The prize table of a Regionals page; empty when the page has none.
pub fn parse_prizes(page: &str) -> PrizeTable {
    let Some(section) = prize_section(page) else {
        return PrizeTable::new();
    };
    tiers(section)
        .into_iter()
        .filter_map(|(heading, list)| {
            let label = one_line(heading);
            let items: Vec<String> = ITEM
                .captures_iter(list)
                .map(|item| one_line(&item[1]))
                .filter(|item| !item.is_empty())
                .collect();
            (!label.is_empty() && !items.is_empty()).then_some(PrizeTier { label, items })
        })
        .collect()
}

/// Every `<h4>` heading followed by a list, with that list, as Python's
/// `<h4[^>]*>((?:(?!<h4\b).)*?)</h4>\s*(?:<section[^>]*>\s*)?<ul[^>]*>(.*?)</ul>` finds them: a heading never
/// runs into the next `<h4`, so a caption without a list doesn't swallow the tier after it.
fn tiers(section: &str) -> Vec<(&str, &str)> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(open) = H4_OPEN.find_at(section, from) {
        match tier_at(section, open.end()) {
            Some((heading, list, end)) => {
                found.push((heading, list));
                from = end;
            }
            None => from = open.start() + 1,
        }
    }
    found
}

/// The heading starting at `content` and its list, and where the list ends: the first `</h4>` before the next
/// `<h4` that a list follows.
fn tier_at(section: &str, content: usize) -> Option<(&str, &str, usize)> {
    let limit = H4_START
        .find_at(section, content)
        .map_or(section.len(), |next| next.start());
    let mut close = content;
    while let Some(offset) = section[close..].find(CLOSE_H4) {
        let at = close + offset;
        if at > limit {
            return None;
        }
        let after = at + CLOSE_H4.len();
        if let Some(list) = TIER_LIST.captures(&section[after..]) {
            let (items, whole) = (list.get(1)?, list.get(0)?);
            return Some((&section[content..at], items.as_str(), after + whole.end()));
        }
        close = after;
    }
    None
}

/// Captioned prize images from the prize section; captions without images are left out.
pub fn parse_prize_pictures(page: &str) -> PrizeGallery {
    let Some(section) = prize_section(page) else {
        return PrizeGallery::new();
    };
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for found in CAPTION_OR_IMAGE.captures_iter(section) {
        let caption = found.get(1).map_or("", |m| m.as_str());
        if !caption.is_empty() {
            groups.push((one_line(caption), Vec::new()));
        } else if let Some((_, urls)) = groups.last_mut() {
            // an empty <h4></h4> reads as an image without an address, as in Python: the site's own address
            let src = found.get(2).map_or("", |m| m.as_str());
            let url = urljoin(BASE_URL, &unescape(src));
            if !urls.contains(&url) {
                urls.push(url);
            }
        }
    }
    groups
        .into_iter()
        .filter(|(caption, urls)| !caption.is_empty() && !urls.is_empty())
        .map(|(caption, urls)| PrizePicture { caption, urls })
        .collect()
}
