/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:46:01.544048
+ Revised: 	2026/12/20 16:31:47.171531
*/

//! What a product's tile and page say of it, and going round its pictures (the Python app's
//! `ui/views/product_page.py`, without the drawing).

use crate::card_rows::{CardBadge, recent_badges};
use crate::products::ProductView;
use bounty_board_core::enlarged::Turn;
use bounty_board_i18n::Translator;
use bounty_board_products::ProductDetails;
use bounty_board_products::products::shown_value_in;
use jiff::Timestamp;
use jiff::civil::Date;

/// Characters of a failed page read's reason shown under the product.
pub const PROBLEM_LENGTH: usize = 200;

/// NEW, CHANGED, the countdown to the release, the category and the shop tags, the same on the tile and the page.
pub fn product_badges(view: &ProductView, now: Timestamp, today: Date) -> Vec<CardBadge> {
    let product = &view.product;
    let days = product.release_date.map(|day| (day - today).get_days());
    let countdown = days.filter(|days| *days >= 0);
    let tags = product.tags.iter().cloned().map(CardBadge::Other);
    recent_badges(view, now)
        .into_iter()
        .chain(countdown.map(|days| CardBadge::Countdown(days.into())))
        .chain([CardBadge::Category(product.category.clone())])
        .chain(tags)
        .collect()
}

/// When it comes out, or came.
pub fn release_text(release: Option<Date>, today: Date, translator: &Translator) -> String {
    let Some(release) = release else {
        return translator.t("products.no_release_date", &[]);
    };
    let key = if release > today {
        "products.out_on"
    } else {
        "products.released_on"
    };
    let date = shown_value_in(translator, "release_date", &release.to_string());
    translator.t(key, &[("date", &date)])
}

/// The pictures on the product's own page; the list's picture until it is read, or when it has none.
///
/// The list keeps its own copy of the box shot under another address, so showing both would show it twice.
pub fn pictures_of(view: &ProductView, details: Option<&ProductDetails>) -> Vec<String> {
    let image = &view.product.image;
    match details {
        Some(details) if !details.pictures.is_empty() => details.pictures.clone(),
        _ if image.is_empty() => Vec::new(),
        _ => vec![image.clone()],
    }
}

/// Where the picture `picked` is among `pictures`: the first one when it is none of them.
pub fn picked_at(pictures: &[String], picked: &str) -> usize {
    let at = pictures.iter().position(|url| url == picked);
    at.unwrap_or(0)
}

/// "2 / 5": which of how many pictures is the one at `at`; nothing when there is no other.
pub fn picture_counter(at: usize, total: usize, translator: &Translator) -> Option<String> {
    let shown = at + 1;
    (total > 1).then(|| translator.t("common.picture_of", &[("n", &shown), ("total", &total)]))
}

/// The picture next to the one `picked`, going round; none when there is no other.
pub fn turned(pictures: &[String], picked: &str, turn: Turn) -> Option<String> {
    let count = pictures.len();
    if count < 2 {
        return None;
    }
    let at = picked_at(pictures, picked);
    let next = match turn {
        Turn::Next => at + 1,
        Turn::Previous => at + count - 1,
    };
    pictures.get(next % count).cloned()
}
