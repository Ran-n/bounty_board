/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:18.583449
+ Revised: 	2026/12/23 04:18:08.612169
*/

//! The differential goldens (`scripts/goldens/a2.py` at tag `v1.0.0`): every parser over every saved page of the
//! site and over broken snippets, the text helpers, `urljoin` and the ticket offers, as the Python app computes them.

use super::fixtures::site;
use crate::html_text::{splitlines, text_of, visible_text};
use crate::offers::offer_lines;
use crate::parser::{
    is_tournament_page, parse_event_pages, parse_page_date, parse_page_locations,
    parse_prize_pictures, parse_prizes, parse_regionals, venue_count,
};
use crate::product_page::parse_product_page;
use crate::products::{page_count, parse_products};
use crate::urls::urljoin;
use serde_json::{Map, Value, json};

fn golden(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("a golden that isn't JSON: {error}"))
}

fn object(value: &Value) -> &Map<String, Value> {
    let object = value
        .as_object()
        .unwrap_or_else(|| panic!("not an object: {value}"));
    assert!(!object.is_empty(), "a golden without cases");
    object
}

fn text(value: &Value) -> &str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("not a string: {value}"))
}

fn iso(date: Option<jiff::civil::Date>) -> Value {
    date.map_or(Value::Null, |date| json!(date.to_string()))
}

/// What every parser makes of `page`, in the golden's shape.
fn parsed(page: &str, page_url: &str) -> Value {
    let details = parse_product_page(page, page_url);
    json!({
        "event_pages": parse_event_pages(page).iter().map(|p| json!({
            "url": p.url, "title": p.title, "kind": p.kind, "period": p.period,
            "tournament": is_tournament_page(p),
        })).collect::<Vec<_>>(),
        "regionals": parse_regionals(page, page_url).iter().map(|r| json!({
            "page_url": r.page_url, "region": r.region, "organizer": r.organizer, "date_text": r.date_text,
            "venue": r.venue, "link": r.link, "registration_note": r.registration_note,
        })).collect::<Vec<_>>(),
        "venue_count": venue_count(page),
        "locations": parse_page_locations(page),
        "page_date": parse_page_date(page),
        "prizes": parse_prizes(page).iter().map(|t| json!({"label": t.label, "items": t.items})).collect::<Vec<_>>(),
        "prize_pictures": parse_prize_pictures(page).iter()
            .map(|p| json!({"caption": p.caption, "urls": p.urls})).collect::<Vec<_>>(),
        "products": parse_products(page).iter().map(|p| json!({
            "link": p.link, "title": p.title, "category": p.category, "release_date": iso(p.release_date),
            "price": p.price, "image": p.image, "tags": p.tags, "listed_on": iso(p.listed_on),
        })).collect::<Vec<_>>(),
        "page_count": page_count(page),
        "product_page": {
            "lead": details.lead, "facts": details.facts.iter().map(|(l, v)| json!([l, v])).collect::<Vec<_>>(),
            "notes": details.notes, "pictures": details.pictures,
        },
    })
}

/// Each part of what was parsed against the golden's, so a failure names the part.
fn assert_parsed(found: &Value, expected: &Value, what: &str) {
    for (part, wanted) in object(expected) {
        assert_eq!(&found[part], wanted, "{part} of {what}");
    }
}

#[test]
fn golden_every_saved_page_parses_as_in_python() {
    let all = site();
    let page_url = text(&all["page_url"]);
    let fixtures = object(&all["fixtures"]);
    assert_eq!(fixtures.len(), 13, "the 13 saved pages");
    for (name, fixture) in fixtures {
        let found = parsed(text(&fixture["html"]), page_url);
        assert_parsed(&found, &fixture["parsed"], name);
    }
}

#[test]
fn golden_broken_snippets_parse_as_in_python() {
    let all = site();
    let page_url = text(&all["page_url"]);
    let snippets = all["snippets"]
        .as_array()
        .unwrap_or_else(|| panic!("no snippets"));
    assert!(!snippets.is_empty());
    for snippet in snippets {
        let html = text(&snippet["html"]);
        assert_parsed(&parsed(html, page_url), &snippet["parsed"], html);
    }
}

#[test]
fn golden_html_reads_as_text_as_in_python() {
    let all = golden(include_str!("../../goldens/text.json"));
    for (html, wanted) in object(&all["text_of"]) {
        assert_eq!(text_of(html), text(wanted), "text of {html:?}");
    }
    for (html, wanted) in object(&all["visible_text"]) {
        assert_eq!(visible_text(html), text(wanted), "visible text of {html:?}");
    }
    for (html, wanted) in object(&all["splitlines"]) {
        assert_eq!(json!(splitlines(html)), *wanted, "lines of {html:?}");
    }
}

#[test]
fn golden_links_join_as_in_python() {
    let all = golden(include_str!("../../goldens/text.json"));
    let cases = all["urljoin"]
        .as_array()
        .unwrap_or_else(|| panic!("no links"));
    assert!(!cases.is_empty());
    for case in cases {
        let (base, link) = (text(&case["base"]), text(&case["link"]));
        assert_eq!(
            urljoin(base, link),
            text(&case["joined"]),
            "{base:?} + {link:?}"
        );
    }
}

#[test]
fn golden_ticket_offers_read_as_in_python() {
    let all = golden(include_str!("../../goldens/offers.json"));
    let page = |key: &str| match key {
        "two blocks" => {
            let ld =
                |block: &str| format!(r#"<script type="application/ld+json">{block}</script>"#);
            ld(r#"{"@type":"Offer","name":"Free?"}"#)
                + &ld(
                    r#"{"@type":["Thing","Offer"],"name":"Entry","price":"12","priceCurrency":"GBP"}"#,
                )
        }
        "linked" => {
            r#"<a href="https://www.eventbrite.co.uk/e/x-1">t</a> https://eventbrite.com/e/y_2"#
                .to_owned()
        }
        block => format!(r#"<script type="application/ld+json">{block}</script>"#),
    };
    for (key, lines) in object(&all) {
        assert_eq!(json!(offer_lines(&page(key))), *lines, "offers of {key:?}");
    }
}
