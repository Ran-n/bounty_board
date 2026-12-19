/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:20.208915
+ Revised: 	2026/12/15 15:20:20.208915
*/

//! `tests/adapters/official_site/test_parser_links_and_prizes.py`: links joined with the page's address, prize
//! tiers kept apart from the captions before them, and the shared HTML helper.

use crate::html_text::{self, without_hidden};
use crate::parser::{parse_prizes, parse_regionals};
use crate::product_page;
use bounty_board_core::events::Regional;
use bounty_board_events::prizes::PrizeTier;
use proptest::prelude::*;

const PAGE_URL: &str = "https://en.onepiece-cardgame.com/events/regional-x.html";

fn listed(href: &str) -> String {
    format!(
        "<h4>Europe</h4>\n<div><h5>Store One</h5>\n<p>Date: June 1, 2026</p><p>Venue: Main St 1, Vigo, Spain</p>\n<p><a href=\"{href}\">Registration</a></p></div>"
    )
}

fn single_page(href: &str) -> String {
    format!(
        "<h2>Event Z</h2><h4>Date</h4><p>June 1, 2026</p><h4>Location</h4><p>Hall, Vigo, Spain</p>\n<a href=\"{href}\">Registration</a>"
    )
}

fn only(regionals: Vec<Regional>) -> Regional {
    let [found] = <[Regional; 1]>::try_from(regionals)
        .unwrap_or_else(|all| panic!("one tournament, not {}", all.len()));
    found
}

/// Relative hrefs were stored as written ("/events/reg/store-one"), which opens nowhere from the app.
#[test]
fn regression_listed_registration_links_are_joined_with_the_page_url() {
    let cases = [
        (
            "/events/reg/store-one",
            "https://en.onepiece-cardgame.com/events/reg/store-one",
        ),
        (
            "store-one.html",
            "https://en.onepiece-cardgame.com/events/store-one.html",
        ),
        (
            "../shop?a=1&amp;b=2",
            "https://en.onepiece-cardgame.com/shop?a=1&b=2",
        ),
        ("https://tickets.example/e/1", "https://tickets.example/e/1"),
    ];
    for (href, absolute) in cases {
        assert_eq!(
            only(parse_regionals(&listed(href), PAGE_URL)).link,
            absolute,
            "{href}"
        );
    }
}

#[test]
fn regression_single_event_page_links_are_joined_with_the_page_url() {
    let cases = [
        ("/tickets/z", "https://en.onepiece-cardgame.com/tickets/z"),
        ("https://tickets.example/e/2", "https://tickets.example/e/2"),
    ];
    for (href, absolute) in cases {
        assert_eq!(
            only(parse_regionals(&single_page(href), PAGE_URL)).link,
            absolute,
            "{href}"
        );
    }
}

proptest! {
    #[test]
    fn property_a_relative_link_always_lands_on_the_page_host(path in "[a-z]{1,8}(/[a-z]{1,8}){0,3}") {
        let found = only(parse_regionals(&listed(&path), PAGE_URL));
        prop_assert!(found.link.starts_with("https://en.onepiece-cardgame.com/"));
    }

    #[test]
    fn property_a_tier_label_is_always_its_own_heading(
        captions in proptest::collection::vec("[abc XYZ]{1,8}", 1..=4)
            .prop_filter("a caption with a letter", |all| all.iter().all(|c| !c.trim().is_empty()))
    ) {
        let headings: String = captions.iter().map(|c| format!("<h4>{c}</h4><img src=x>")).collect();
        let page = format!("<h3>Prize</h3>{headings}<h4>Tier</h4><ul><li>x</li></ul>");
        prop_assert_eq!(parse_prizes(&page), vec![PrizeTier::new("Tier", &["x"])]);
    }
}

/// `<h4>(.*?)</h4>` is lazy, but it began at the caption and, finding no list after it, ran on to the next tier's
/// `</h4>`: the label became "Playmat image Champion".
#[test]
fn regression_a_caption_before_a_tier_does_not_become_part_of_its_label() {
    let page = concat!(
        "<h3>Prize</h3>",
        "<h4>Playmat image</h4><img src=x>",
        "<h4>Champion</h4><ul><li>Playmat</li></ul>",
        "<h4>Top 4</h4><section><ul><li>Pack</li></ul></section>"
    );
    assert_eq!(
        parse_prizes(page),
        [
            PrizeTier::new("Champion", &["Playmat"]),
            PrizeTier::new("Top 4", &["Pack"])
        ]
    );
}

#[test]
fn test_several_captions_in_a_row_before_a_tier() {
    let page = "<h3>Prize</h3><h4>A</h4><h4>B</h4><h4>Winner</h4><ul><li>Pack</li></ul>";
    assert_eq!(parse_prizes(page), [PrizeTier::new("Winner", &["Pack"])]);
}

#[test]
fn test_the_hidden_markup_pattern_is_the_html_helpers() {
    assert!(std::ptr::eq(
        product_page::HIDDEN_MARKUP,
        html_text::HIDDEN_MARKUP
    ));
}

#[test]
fn test_templates_are_hidden_for_the_product_pages_too() {
    let page = "a<template>x</template>b<!-- c --><style>y</style>";
    assert_eq!(without_hidden(page, ""), "ab");
}
