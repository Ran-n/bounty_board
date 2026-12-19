/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:02.874618
+ Revised: 	2026/12/15 15:19:02.874618
*/

//! Prize support listed on a tournament page. Every event on that page shares it.
//!
//! The page lists the prize table first (placing → items), then pictures of the prizes, each under a caption that
//! mostly repeats an item's name ("Promotion Playmat -Regional 26-27 Champion"). [`pictures_for`] pairs them.
//!
//! Pure data, no I/O.

use bounty_board_core::events::FieldChange;
use bounty_board_core::text::casefold;
use regex::Regex;
use std::sync::LazyLock;

/// One placing on the prize table, e.g. "Top 8" with its items.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PrizeTier {
    pub label: String,
    pub items: Vec<String>,
}

impl PrizeTier {
    pub fn new(label: &str, items: &[&str]) -> Self {
        Self {
            label: label.to_owned(),
            items: items.iter().map(|item| (*item).to_owned()).collect(),
        }
    }
}

/// Tiers in the order the site lists them (participation first, champion last).
pub type PrizeTable = Vec<PrizeTier>;

/// Images the page shows under one caption (a prize, or a pack with its featured cards).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PrizePicture {
    pub caption: String,
    pub urls: Vec<String>,
}

impl PrizePicture {
    pub fn new(caption: &str, urls: &[&str]) -> Self {
        Self {
            caption: caption.to_owned(),
            urls: urls.iter().map(|url| (*url).to_owned()).collect(),
        }
    }
}

pub type PrizeGallery = Vec<PrizePicture>;

/// Change-history field name for a page's prize table.
pub const PRIZES_FIELD: &str = "prizes";

/// A trailing "x1" count.
static COUNT: LazyLock<Regex> = LazyLock::new(|| compiled(r"(?i)\s*x\s*\d+\s*$"));
/// A "*note" on the last line (Python's `$` also matches before a final line break, which is kept).
static NOTE: LazyLock<Regex> = LazyLock::new(|| compiled(r"\*.*(\n?)$"));
static NOT_ALNUM: LazyLock<Regex> = LazyLock::new(|| compiled(r"[^0-9a-z]"));

fn compiled(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap_or_else(|error| panic!("bad pattern {pattern}: {error}"))
}

/// Image URLs for one prize item ("Promotion Playmat -Regional 26-27 Champion- x1").
pub fn pictures_for<'a>(item: &str, gallery: &'a [PrizePicture]) -> &'a [String] {
    let wanted = key(item);
    gallery
        .iter()
        .find(|picture| claims(&wanted, &key(&picture.caption)))
        .map_or(&[], |picture| picture.urls.as_slice())
}

/// Whether an item's key takes a caption's: an empty caption key ("*note" alone, a caption in another script)
/// would prefix every item, so it takes none.
fn claims(item: &str, caption: &str) -> bool {
    !caption.is_empty() && item.starts_with(caption)
}

/// Pictures no prize item claims (e.g. a pack's contents), to show after the table.
pub fn unmatched(table: &[PrizeTier], gallery: &[PrizePicture]) -> PrizeGallery {
    let items: Vec<String> = table
        .iter()
        .flat_map(|tier| tier.items.iter().map(|item| key(item)))
        .collect();
    gallery
        .iter()
        .filter(|picture| {
            let caption = key(&picture.caption);
            !items.iter().any(|item| claims(item, &caption))
        })
        .cloned()
        .collect()
}

/// Comparison form: no "x1" count, no "*note", letters and digits only, lower case.
fn key(text: &str) -> String {
    let without_note = NOTE.replace(text, "$1");
    let without_count = COUNT.replace(&without_note, "");
    NOT_ALNUM
        .replace_all(&casefold(&without_count), "")
        .into_owned()
}

/// The page's prize table as a recorded change, or `None` when nothing changed.
pub fn prize_change(old: &[PrizeTier], new: &[PrizeTier]) -> Option<FieldChange> {
    (old != new).then(|| FieldChange::new(PRIZES_FIELD, describe(old), describe(new)))
}

/// One line, champion first: "Champion: Playmat, Sleeves | Top 8: Pack x2".
pub fn describe(table: &[PrizeTier]) -> String {
    table
        .iter()
        .rev()
        .map(|tier| format!("{}: {}", tier.label, tier.items.join(", ")))
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Short summary for tight spaces: the champion's first item, else the last tier's.
pub fn headline(table: &[PrizeTier]) -> String {
    table
        .iter()
        .rev()
        .find_map(|tier| {
            tier.items
                .first()
                .map(|item| format!("{}: {item}", tier.label))
        })
        .unwrap_or_default()
}

/// The picture that best shows a page's prizes: the highest placing's first prize with one, else the gallery's
/// first picture; `""` when the page has none.
pub fn cover(table: &[PrizeTier], gallery: &[PrizePicture]) -> String {
    let prized = table
        .iter()
        .rev()
        .flat_map(|tier| &tier.items)
        .find_map(|item| pictures_for(item, gallery).first());
    prized
        .or_else(|| gallery.iter().find_map(|picture| picture.urls.first()))
        .cloned()
        .unwrap_or_default()
}
