/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:15.513554
+ Revised: 	2026/12/20 01:11:45.449450
*/

//! HTML parsing for the official site's product list (/products/).
//!
//! Server-rendered and paged (`?page=N`, about 12 products a page; the pager gives the last page in
//! `<span class="pageMax">`). Each product is `<li class="linkListColBox" data-cat="boosters|decks|others">`
//! holding a link to its page, a lazy-loaded `<img data-src>`, `<span class="linkListColTag">` shop tags, an
//! `<h4 class="linkListColTitle">` title, the release date as `<time datetime="YYYY-MM-DD">` (missing for
//! made-to-order goods) and the price in `<p class="linkListColPrice">…<span class="data">`. Pictures put up since
//! the 2026 site redesign sit under a dated path (`/onepiececg/bccard/en/products/2026/09/28/…`): the day the
//! product was put up. Older ones (`/renewal/images/products/…`) carry no date.

use crate::html_text::{compiled, text_of, unescape};
use crate::urls::urljoin;
use bounty_board_core::python::numbers::parse_int;
use bounty_board_core::text::{casefold, strip};
use bounty_board_products::Product;
use jiff::civil::Date;
use regex::Regex;
use std::sync::LazyLock;

pub const PRODUCTS_URL: &str = "https://en.onepiece-cardgame.com/products/";

static ITEM: LazyLock<Regex> = LazyLock::new(|| {
    compiled(r#"(?s)<li\s+class="linkListColBox"(?:\s+data-cat="([^"]*)")?[^>]*>(.*?)</li>"#)
});
static LINK: LazyLock<Regex> = LazyLock::new(|| compiled(r#"(?s)<a\s+href="([^"]+)""#));
static IMAGE: LazyLock<Regex> =
    LazyLock::new(|| compiled(r#"(?s)<img\b[^>]*?\bdata-src="([^"]+)""#));
static TAG: LazyLock<Regex> =
    LazyLock::new(|| compiled(r#"(?s)class="linkListColTag"[^>]*>(.*?)</span>"#));
static TITLE: LazyLock<Regex> =
    LazyLock::new(|| compiled(r#"(?s)<h4\s+class="linkListColTitle"[^>]*>(.*?)</h4>"#));
static RELEASE: LazyLock<Regex> =
    LazyLock::new(|| compiled(r#"(?s)<time\b[^>]*\bdatetime="(\d{4}-\d{2}-\d{2})""#));
static PRICE: LazyLock<Regex> = LazyLock::new(|| {
    compiled(r#"(?s)class="linkListColPrice"[^>]*>.*?<span class="data">(.*?)</span>"#)
});
static PAGE_MAX: LazyLock<Regex> =
    LazyLock::new(|| compiled(r#"(?s)class="pageMax"[^>]*>\s*(\d+)\s*<"#));
static UPLOAD_DAY: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"/products?/(\d{4})/(\d{2})/(\d{2})/"));

/// The address of a page of the list.
pub fn page_url(number: usize) -> String {
    if number <= 1 {
        PRODUCTS_URL.to_owned()
    } else {
        format!("{PRODUCTS_URL}?page={number}")
    }
}

/// How many pages the list has (1 when the pager is missing).
pub fn page_count(page: &str) -> usize {
    PAGE_MAX.captures(page).map_or(1, |found| {
        let pages =
            parse_int(&found[1]).map_or(usize::MAX, |n| usize::try_from(n).unwrap_or(usize::MAX));
        pages.max(1)
    })
}

/// The products on one page of the list, in its order; items without a link or title are skipped.
pub fn parse_products(page: &str) -> Vec<Product> {
    ITEM.captures_iter(page)
        .filter_map(|item| {
            let category = item.get(1).map_or("", |m| m.as_str());
            product(category, item.get(2)?.as_str())
        })
        .collect()
}

fn product(category: &str, block: &str) -> Option<Product> {
    let link = LINK.captures(block)?;
    let title = text_of(&TITLE.captures(block)?[1]);
    if title.is_empty() {
        return None;
    }
    let image = IMAGE.captures(block);
    Some(Product {
        link: urljoin(PRODUCTS_URL, &unescape(&link[1])),
        title,
        category: casefold(strip(category)),
        release_date: RELEASE
            .captures(block)
            .and_then(|found| iso_date(&found[1])),
        price: PRICE
            .captures(block)
            .map_or_else(String::new, |found| text_of(&found[1])),
        image: image.as_ref().map_or_else(String::new, |found| {
            urljoin(PRODUCTS_URL, &unescape(&found[1]))
        }),
        tags: TAG
            .captures_iter(block)
            .map(|tag| text_of(&tag[1]))
            .filter(|tag| !tag.is_empty())
            .collect(),
        listed_on: image.and_then(|found| upload_day(&found[1])),
    })
}

/// The day a picture was put up, from its dated path.
fn upload_day(src: &str) -> Option<Date> {
    let found = UPLOAD_DAY.captures(src)?;
    iso_date(&format!("{}-{}-{}", &found[1], &found[2], &found[3]))
}

/// A `YYYY-MM-DD` day; `None` when there is no such day (or its digits aren't ASCII, as Python's
/// `date.fromisoformat`).
fn iso_date(text: &str) -> Option<Date> {
    if !text.is_ascii() {
        return None;
    }
    text.parse().ok().filter(|day: &Date| day.year() >= 1)
}
