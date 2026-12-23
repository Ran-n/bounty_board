/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:42.416789
+ Revised: 	2026/12/15 15:19:42.416789
*/

//! Products: boosters, decks and other goods listed on the official site's product page, with their release date
//! and price.
//!
//! The list gives no product ID. A product is known by its link and title together, since one page can describe
//! several products (the four starter decks of one release share a page). A product whose title changed while its
//! link stayed the only one of its kind is the same product, renamed.
//!
//! The list is paged and its order isn't stable between pages, so a product missing from one read says nothing:
//! products are never reported removed. For the same reason a product seen for the first time isn't necessarily
//! news: one listed for years may simply have been skipped by every earlier read. [`is_announcement`] tells the
//! two apart.

use bounty_board_core::events::FieldChange;
use bounty_board_i18n::Translator;
use jiff::Timestamp;
use jiff::civil::Date;
use std::hash::{Hash, Hasher};

/// The site's own category keys, in its display order.
pub const PRODUCT_CATEGORIES: [&str; 3] = ["boosters", "decks", "others"];
/// How many days earlier than the previous read a product may say it was put up and still be news (dates are whole
/// days).
pub const LISTED_SLACK_DAYS: i32 = 1;
/// A release day alert is still sent this many days late (the PC was off on the day).
pub const RELEASE_GRACE_DAYS: i32 = 3;

/// One product of the list. Two products are equal whatever their `listed_on` (only as read; not stored).
#[derive(Debug, Clone, Eq, Default)]
pub struct Product {
    pub link: String,
    pub title: String,
    /// The site's category key (see [`PRODUCT_CATEGORIES`]); kept as given when it is a new one.
    pub category: String,
    /// `None` while the site gives none (made-to-order and announced products).
    pub release_date: Option<Date>,
    /// As published ("USD $4.99 per pack"); empty when the site gives none.
    pub price: String,
    pub image: String,
    /// Where it is sold, as published ("PREMIUM BANDAI", "Official Shops Exclusive").
    pub tags: Vec<String>,
    /// The day the site put it up, when the list says.
    pub listed_on: Option<Date>,
}

impl Product {
    /// What a product is known by: its link and title.
    pub fn key(&self) -> (&str, &str) {
        (&self.link, &self.title)
    }

    /// Not out yet: released after `today`, or no release date given.
    pub fn is_upcoming(&self, today: Date) -> bool {
        self.release_date.is_none_or(|release| release > today)
    }

    fn compared(&self) -> (&str, &str, &str, Option<Date>, &str, &str, &[String]) {
        let (link, title, category) = (&self.link, &self.title, &self.category);
        (
            link,
            title,
            category,
            self.release_date,
            &self.price,
            &self.image,
            &self.tags,
        )
    }
}

impl PartialEq for Product {
    fn eq(&self, other: &Self) -> bool {
        self.compared() == other.compared()
    }
}

impl Hash for Product {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.compared().hash(state);
    }
}

/// What a product's own page adds to the list: read when the product is opened, never stored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProductDetails {
    /// Description paragraphs, as published.
    pub lead: Vec<String>,
    /// (label, value) pairs as published: ("Contents", "127+1 types in total"), ("Rarities", ...).
    pub facts: Vec<(String, String)>,
    /// The fine print ("*The illustration may differ somewhat from the final product.").
    pub notes: Vec<String>,
    /// Every picture of the product on its page, in page order.
    pub pictures: Vec<String>,
}

/// A stored product and its ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredProduct {
    pub id: i64,
    pub product: Product,
}

/// A stored product with its history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackedProduct {
    pub id: i64,
    pub product: Product,
    pub first_seen: Timestamp,
    pub last_changed_at: Option<Timestamp>,
    /// It was news when first seen (see [`is_announcement`]).
    pub announced: bool,
}

/// Whether the release day alert of a product out on `release` is due `today`.
///
/// Due on the day and, as a catch-up, for [`RELEASE_GRACE_DAYS`] after it, but only for a product the app knew
/// (`seen`: the day it was first listed) before it came out: one first read after the fact is no news.
pub fn release_alert_due(release: Date, today: Date, seen: Date) -> bool {
    let late = (today - release).get_days();
    (0..=RELEASE_GRACE_DAYS).contains(&late) && seen <= release
}

/// Whether a product seen for the first time, after an earlier read of the list, is news.
///
/// It is when the site put it up since `previous_read`; when the list doesn't say, when it isn't out yet. A product
/// already out, or put up long before, was only missed by the earlier reads.
pub fn is_announcement(product: &Product, previous_read: Date, today: Date) -> bool {
    match product.listed_on {
        Some(listed) => (previous_read - listed).get_days() <= LISTED_SLACK_DAYS,
        None => product.release_date.is_none_or(|release| release >= today),
    }
}

/// A category in the language in use ("boosters" → "Boosters"); a new one as the site names it.
pub fn category_label(category: &str) -> String {
    category_label_in(bounty_board_i18n::shared(), category)
}

/// [`category_label`] in `translator`'s language.
pub fn category_label_in(translator: &Translator, category: &str) -> String {
    translator.label("product_category", category)
}

/// How a tracked field is stored.
pub type Shown = fn(&Product) -> String;

/// Tracked fields and their stored form, the same in every language ([`shown_value`] translates it).
pub const PRODUCT_FIELDS: [(&str, Shown); 4] = [
    ("title", |p| p.title.clone()),
    ("category", |p| p.category.clone()),
    ("release_date", |p| {
        p.release_date
            .map(|date| date.to_string())
            .unwrap_or_default()
    }),
    ("price", |p| p.price.clone()),
];

/// A stored product field (see [`PRODUCT_FIELDS`]) in the language in use; other values unchanged.
pub fn shown_value(name: &str, stored: &str) -> String {
    shown_value_in(bounty_board_i18n::shared(), name, stored)
}

/// [`shown_value`] in `translator`'s language.
pub fn shown_value_in(translator: &Translator, name: &str, stored: &str) -> String {
    if stored.is_empty() {
        return String::new();
    }
    match name {
        "release_date" => stored.parse::<Date>().ok().map_or_else(
            || stored.to_owned(),
            |date| shown_date(translator, date, stored),
        ),
        "category" => category_label_in(translator, stored),
        _ => stored.to_owned(),
    }
}

fn shown_date(translator: &Translator, date: Date, stored: &str) -> String {
    translator
        .format_date(date.into(), "date")
        .unwrap_or_else(|error| {
            tracing::error!(target: "bounty_board::products", "the date {stored} can't be shown: {error}");
            stored.to_owned()
        })
}

/// The tracked fields that differ between `old` and `new`, in [`PRODUCT_FIELDS`] order.
pub fn product_changes(old: &Product, new: &Product) -> Vec<FieldChange> {
    PRODUCT_FIELDS
        .iter()
        .filter_map(|(name, shown)| {
            let (was, now) = (shown(old), shown(new));
            (was != now).then(|| FieldChange::new(*name, was, now))
        })
        .collect()
}
