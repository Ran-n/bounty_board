/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:20.424706
+ Revised: 	2026/12/15 15:20:20.424706
*/

//! `tests/adapters/test_ticket_pages.py`, the offers: schema.org offers turned into price lines.

use super::ticket_pages::{EVENTBRITE, HUMANITIX};
use crate::offers::offer_lines;

#[test]
fn test_offer_lines_name_each_offer_and_fall_back_to_the_event_name() {
    assert_eq!(
        offer_lines(HUMANITIX),
        [
            "Regionals Competitor Entry Price: 65 AUD",
            "Spectator Price: 0 AUD"
        ]
    );
    assert_eq!(
        offer_lines(EVENTBRITE),
        ["One Piece Offline Regional - Knoxville Price: 37.0 USD"]
    );
}

#[test]
fn test_offer_lines_ignore_broken_or_priceless_data() {
    let page = concat!(
        r#"<script type="application/ld+json">{not json</script>"#,
        r#"<script type="application/ld+json">{"@type":"Offer","name":"Free?"}</script>"#
    );
    assert!(offer_lines(page).is_empty());
}

pub(super) fn ld(json: &str) -> String {
    format!(r#"<script type="application/ld+json">{json}</script>"#)
}

/// A list-valued `@type` without an offer raised TypeError (a list tested against a set), which ended the
/// ticket-price refresh for every later Regional.
#[test]
fn regression_a_type_that_is_not_one_name_is_no_offer_and_no_crash() {
    for kind in [
        r#"["Product", "Thing"]"#,
        r#"[["Offer"]]"#,
        r#"{"a": 1}"#,
        "7",
        "null",
    ] {
        let data = format!(
            r#"{{"@type": {kind}, "name": "Regional", "offers": {{"@type": "Offer", "price": 5, "priceCurrency": "EUR"}}}}"#
        );
        assert_eq!(offer_lines(&ld(&data)), ["Regional Price: 5 EUR"], "{kind}");
    }
}

#[test]
fn test_a_type_listing_an_offer_among_others_is_an_offer() {
    let data =
        r#"{"@type": ["Thing", "Offer"], "name": "Entry", "price": "12", "priceCurrency": "GBP"}"#;
    assert_eq!(offer_lines(&ld(data)), ["Entry Price: 12 GBP"]);
}
