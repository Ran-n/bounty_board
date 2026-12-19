/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:15.121280
+ Revised: 	2026/12/15 15:20:15.121280
*/

//! A product's own page, which comes in two layouts:
//!
//! - since 2026: a lead (`mvColLead` or the `articleColHead` paragraph), a FEATURES block of `text-area` texts
//!   and pictures, and PRODUCT DETAILS: a picture slider and `<dl><dt>label</dt><dd>value</dd></dl>` facts in
//!   `detailColStatus`, then a `<ul>` of fine print;
//! - before: a `topCatchphrase`, sections with `<p class="mtM">` texts and card pictures, and `prodStatusBox`
//!   facts (`<h4 class="prodStatusTit">` label, the rest its value).
//!
//! Related products and news at the bottom of either are left out.

pub use crate::html_text::HIDDEN_MARKUP;
use crate::html_text::{compiled, splitlines, text_of, unescape, without_hidden};
use crate::urls::urljoin;
use bounty_board_core::text::strip;
use bounty_board_products::ProductDetails;
use regex::Regex;
use std::sync::LazyLock;

static MAIN: LazyLock<Regex> = LazyLock::new(|| compiled(r"(?s)<main\b.*?</main>"));
static RELATED: LazyLock<Regex> =
    LazyLock::new(|| compiled(r#"<(?:section|div)\s+class="(?:relatedCol|infoCol)\b"#));
static ANY_IMAGE: LazyLock<Regex> = LazyLock::new(|| compiled(r"(?s)<img\b[^>]*>"));
static SRC: LazyLock<Regex> = LazyLock::new(|| compiled(r#"\b(data-src|src)="([^"]+)""#));
/// Placeholders, backgrounds, banners, arrows and other products' thumbnails.
static NOT_A_PICTURE: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"(?i)img_thumbnail|/bg_|/common/|bnr|logo|icon|\.svg\b"));
static LEAD: LazyLock<Regex> = LazyLock::new(|| {
    compiled(concat!(
        r#"(?s)class="(?:mvColLead|topCatchphrase)"[^>]*>(.*?)</div>"#,
        r#"|class="articleColHead"[^>]*>.*?</h2>(.*?)</div>"#,
        r#"|class="text-area"[^>]*>(.*?)</div>"#,
        r#"|<p class="mtM">(.*?)</p>"#,
    ))
});
static NEW_FACTS: LazyLock<Regex> =
    LazyLock::new(|| compiled(r#"(?s)class="detailColStatus"(.*?)</section>"#));
static DT_DD: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"(?s)<dt[^>]*>(.*?)</dt>\s*<dd[^>]*>(.*?)</dd>"));
static OLD_FACT_LABEL: LazyLock<Regex> =
    LazyLock::new(|| compiled(r#"class="prodStatusTit"[^>]*>"#));
static ITEM_TEXT: LazyLock<Regex> = LazyLock::new(|| compiled(r"(?s)<li[^>]*>(.*?)</li>"));

/// Where an old layout's fact ends (Python's lookahead, found by hand).
const OLD_FACT_ENDS: [&str; 3] = [
    r#"<div class="prodStatusBox""#,
    r#"<div class="commonNoticeBox"#,
    "</section>",
];
const BULLET: char = '・';

/// What a product's page says beyond the list (see the module notes); empty parts when it says nothing.
pub fn parse_product_page(page: &str, url: &str) -> ProductDetails {
    let main = without_hidden(MAIN.find(page).map_or(page, |found| found.as_str()), " ");
    let main = RELATED
        .find(&main)
        .map_or(main.as_str(), |related| &main[..related.start()]);
    let facts = facts(main);
    let notes = unique(
        ITEM_TEXT
            .captures_iter(main)
            .map(|item| text_of(&item[1]))
            .filter(|text| text.starts_with('*')),
    );
    let in_facts: Vec<&str> = facts
        .iter()
        .flat_map(|(_, value)| splitlines(value))
        .collect();
    ProductDetails {
        lead: unique(LEAD.captures_iter(main).flat_map(|found| {
            let group = found
                .iter()
                .skip(1)
                .flatten()
                .next()
                .map_or("", |m| m.as_str());
            splitlines(&text_of(group))
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })),
        notes: notes
            .into_iter()
            .filter(|note| !in_facts.contains(&note.as_str()))
            .collect(),
        pictures: pictures(main, url),
        facts,
    }
}

fn facts(main: &str) -> Vec<(String, String)> {
    let mut pairs: Vec<(&str, &str)> = NEW_FACTS
        .captures_iter(main)
        .filter_map(|block| block.get(1))
        .flat_map(|block| {
            DT_DD
                .captures_iter(block.as_str())
                .filter_map(|pair| Some((pair.get(1)?.as_str(), pair.get(2)?.as_str())))
                .collect::<Vec<_>>()
        })
        .collect();
    pairs.extend(old_facts(main));
    let mut found: Vec<(String, String)> = Vec::new();
    for (label, value) in pairs {
        let text = text_of(value);
        let lines: Vec<&str> = splitlines(&text)
            .into_iter()
            .map(|line| strip(line.strip_prefix(BULLET).unwrap_or(line)))
            .filter(|line| !line.is_empty())
            .collect();
        let (name, text) = (text_of(label), lines.join("\n"));
        let fact = (name, text);
        if !fact.0.is_empty() && !fact.1.is_empty() && !found.contains(&fact) {
            found.push(fact);
        }
    }
    found
}

/// The old layout's facts: each label, and what follows it up to the next box or the section's end (Python's
/// `prodStatusTit"[^>]*>(.*?)</h4>(.*?)(?=<div class="prodStatusBox"|<div class="commonNoticeBox|</section>)`).
fn old_facts(main: &str) -> Vec<(&str, &str)> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(open) = OLD_FACT_LABEL.find_at(main, from) {
        let Some(close) = main[open.end()..].find("</h4>").map(|at| open.end() + at) else {
            break;
        };
        let value_start = close + "</h4>".len();
        let ends = OLD_FACT_ENDS
            .iter()
            .filter_map(|end| main[value_start..].find(end))
            .min();
        let Some(length) = ends else {
            break; // no later label has an end either
        };
        found.push((
            &main[open.end()..close],
            &main[value_start..value_start + length],
        ));
        from = value_start + length;
    }
    found
}

fn pictures(main: &str, url: &str) -> Vec<String> {
    unique(ANY_IMAGE.find_iter(main).filter_map(|tag| {
        let (mut data_src, mut src) = (None, None);
        for found in SRC.captures_iter(tag.as_str()) {
            let value = found.get(2).map(|m| m.as_str());
            if &found[1] == "data-src" {
                data_src = value;
            } else {
                src = value;
            }
        }
        let chosen = data_src.or(src)?;
        (!NOT_A_PICTURE.is_match(chosen)).then(|| urljoin(url, &unescape(chosen)))
    }))
}

/// Each text once, in the order first met; empty ones left out.
fn unique(texts: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for text in texts {
        if !text.is_empty() && !found.contains(&text) {
            found.push(text);
        }
    }
    found
}
