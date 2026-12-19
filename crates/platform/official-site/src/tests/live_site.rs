/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:20.300309
+ Revised: 	2026/12/15 15:20:20.300309
*/

//! `tests/adapters/official_site/test_live_site.py`: the parser against the real site, which changes. Live: run
//! only at the release gate, through Tor or a proxy (`ALL_PROXY`, as the app reads it), with
//! `cargo test -p bounty-board-official-site -- --ignored`. A failure names the page whose layout the parser
//! doesn't know, which the app would otherwise only report at run time.

use crate::source::{OfficialSite, SiteClient};
use bounty_board_core::events::EventPage;
use bounty_board_events::ports::EventSource;
use bounty_board_http::{Client, Route};
use bounty_board_products::ProductSource;
use std::collections::{BTreeMap, BTreeSet};

fn site() -> OfficialSite {
    let client = Client::new(&Route::Environment).unwrap_or_else(|error| panic!("{error}"));
    OfficialSite::new(SiteClient::new(client))
}

fn pages(site: &OfficialSite) -> Vec<EventPage> {
    site.fetch_event_pages()
        .unwrap_or_else(|error| panic!("{error}"))
}

#[test]
#[ignore = "live: needs the network; release gate only"]
fn test_the_events_list_still_has_tournament_pages() {
    let site = site();
    let pages = pages(&site);
    assert!(!pages.is_empty() && !site.tournament_pages(&pages).is_empty());
}

#[test]
#[ignore = "live: needs the network; release gate only"]
fn test_no_tournament_page_names_a_venue_the_parser_misses() {
    let site = site();
    let mut missed = BTreeMap::new();
    for url in site.tournament_pages(&pages(&site)) {
        let found = site
            .fetch_regionals(&url)
            .unwrap_or_else(|error| panic!("{url}: {error}"));
        if found.missed > 0 {
            missed.insert(url, found.missed);
        }
    }
    assert!(
        missed.is_empty(),
        "venues not read (page → count): {missed:?}"
    );
}

#[test]
#[ignore = "live: needs the network; release gate only"]
fn test_tournaments_are_found_with_a_region_and_venue() {
    let site = site();
    let found: Vec<_> = site
        .tournament_pages(&pages(&site))
        .iter()
        .flat_map(|url| {
            site.fetch_regionals(url)
                .unwrap_or_else(|error| panic!("{url}: {error}"))
                .regionals
        })
        .collect();
    assert!(!found.is_empty());
    assert!(
        found
            .iter()
            .all(|r| !r.region.is_empty() && !r.venue.is_empty() && !r.date_text.is_empty())
    );
}

#[test]
#[ignore = "live: needs the network; release gate only"]
fn test_every_other_page_can_be_located_or_says_nothing() {
    let site = site();
    let pages = pages(&site);
    let tournaments: BTreeSet<String> = site.tournament_pages(&pages).into_iter().collect();
    for page in pages.iter().filter(|page| !tournaments.contains(&page.url)) {
        assert!(site.fetch_locations(&page.url).is_ok(), "{}", page.url);
    }
}

#[test]
#[ignore = "live: needs the network; release gate only"]
fn test_the_product_list_reads_with_titles_categories_and_prices() {
    let products = site()
        .fetch_products()
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(products.len() > 100);
    assert!(
        products
            .iter()
            .all(|p| !p.title.is_empty() && p.link.starts_with("https://"))
    );
    let categories: BTreeSet<&str> = products.iter().map(|p| p.category.as_str()).collect();
    assert!(
        ["boosters", "decks", "others"]
            .iter()
            .all(|c| categories.contains(c))
    );
    let half = products.len() / 2;
    assert!(products.iter().filter(|p| p.release_date.is_some()).count() > half);
    assert!(products.iter().filter(|p| !p.price.is_empty()).count() > half);
}
