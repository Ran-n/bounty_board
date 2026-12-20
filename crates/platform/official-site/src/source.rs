/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:16.922546
+ Revised: 	2026/12/20 01:11:46.890582
*/

//! `EventSource` and `ProductSource` for the official English site: pages downloaded with the app's HTTP client,
//! parsed with [`crate::parser`] (events) and [`crate::products`].

use crate::parser::{
    BASE_URL, EVENTS_URL, is_tournament_page, parse_event_pages, parse_page_locations,
    parse_prize_pictures, parse_prizes, parse_regionals, venue_count,
};
use crate::product_page::parse_product_page;
use crate::products::{PRODUCTS_URL, page_count, page_url, parse_products};
use bounty_board_core::events::EventPage;
use bounty_board_core::failures::SourceError;
use bounty_board_core::fan_out::{Outcomes, Plan, fan_out};
use bounty_board_core::python::repr::texts_repr;
use bounty_board_events::ports::{EventSource, RegionalsPage};
use bounty_board_http::Client;
use bounty_board_products::{Product, ProductDetails, ProductSource};

const TARGET: &str = "bounty_board::official_site";

/// Pages of the product list read at most (it had 18 in October 2026), so a broken pager can't loop for long.
pub const MAX_PRODUCT_PAGES: usize = 60;
/// Pages of the product list read side by side: the same cap a check keeps for the site's event pages.
pub const PRODUCT_PAGES_AT_ONCE: usize = 6;

/// The site's pages, as text. Errors are the site's failure kinds: a page that is gone (HTTP 404) is
/// `Missing`, any other failure `Unreachable`; the detail names the address without its query.
#[derive(Clone)]
pub struct SiteClient {
    client: Client,
    origin: Option<String>,
}

impl SiteClient {
    pub fn new(client: Client) -> Self {
        Self {
            client,
            origin: None,
        }
    }

    /// The same client fetching the site's pages from `origin` (`http://127.0.0.1:port`) instead: a local
    /// stand-in for the site, in tests.
    pub fn from_origin(client: Client, origin: &str) -> Self {
        Self {
            client,
            origin: Some(origin.trim_end_matches('/').to_owned()),
        }
    }

    /// The page's text. The HTTP client logs a failure, its address without the query (which can hold the
    /// user's position).
    pub fn fetch(&self, url: &str) -> Result<String, SourceError> {
        let target = match (&self.origin, url.strip_prefix(BASE_URL)) {
            (Some(origin), Some(path)) => format!("{origin}{path}"),
            _ => url.to_owned(),
        };
        self.client.fetch_text(&target).map_err(|error| {
            if error.is_missing() {
                SourceError::Missing(error.to_string())
            } else {
                SourceError::Unreachable(error.to_string())
            }
        })
    }
}

/// The official site.
#[derive(Clone)]
pub struct OfficialSite {
    client: SiteClient,
    max_product_pages: usize,
}

impl OfficialSite {
    pub fn new(client: SiteClient) -> Self {
        Self {
            client,
            max_product_pages: MAX_PRODUCT_PAGES,
        }
    }

    /// The same site, reading at most `pages` pages of the product list.
    pub fn with_max_product_pages(self, pages: usize) -> Self {
        Self {
            max_product_pages: pages,
            ..self
        }
    }

    fn rest_of_list(
        outcomes: &mut Outcomes<'_, String, String, SourceError>,
        products: &mut Vec<Product>,
    ) -> Result<(), SourceError> {
        for outcome in outcomes {
            // in the site's order; one page failing fails the read (a bug is raised again)
            products.extend(parse_products(&outcome.into_result()?));
        }
        Ok(())
    }
}

impl EventSource for OfficialSite {
    fn events_url(&self) -> &str {
        EVENTS_URL
    }

    fn fetch_event_pages(&self) -> Result<Vec<EventPage>, SourceError> {
        let pages = parse_event_pages(&self.client.fetch(EVENTS_URL)?);
        if pages.is_empty() {
            return Err(SourceError::Layout(format!(
                "no event cards found on {EVENTS_URL}; the site layout may have changed"
            )));
        }
        tracing::info!(target: TARGET, "found {} event pages", pages.len());
        Ok(pages)
    }

    fn tournament_pages(&self, pages: &[EventPage]) -> Vec<String> {
        let mut urls: Vec<String> = pages
            .iter()
            .filter(|page| is_tournament_page(page))
            .map(|page| page.url.clone())
            .collect();
        urls.sort();
        urls
    }

    fn fetch_regionals(&self, page_url: &str) -> Result<RegionalsPage, SourceError> {
        let page = self.client.fetch(page_url)?;
        let regionals = parse_regionals(&page, page_url);
        let missed = venue_count(&page).saturating_sub(regionals.len());
        let found = RegionalsPage {
            regionals,
            prizes: parse_prizes(&page),
            pictures: parse_prize_pictures(&page),
            missed,
        };
        tracing::info!(
            target: TARGET,
            "found {} regionals and {} prize tiers on {page_url}",
            found.regionals.len(),
            found.prizes.len()
        );
        Ok(found)
    }

    fn fetch_locations(&self, page_url: &str) -> Result<Vec<String>, SourceError> {
        let locations = parse_page_locations(&self.client.fetch(page_url)?);
        let shown = texts_repr(&locations); // Python's `%r`: ['a', 'b']
        tracing::info!(target: TARGET, "locations of {page_url}: {shown}");
        Ok(locations)
    }
}

impl ProductSource for OfficialSite {
    fn fetch_products(&self) -> Result<Vec<Product>, SourceError> {
        let first = self.client.fetch(PRODUCTS_URL)?;
        let mut pages = page_count(&first);
        if pages > self.max_product_pages {
            tracing::warn!(
                target: TARGET,
                "the product list has {pages} pages; reading the first {}",
                self.max_product_pages
            );
            pages = self.max_product_pages;
        }
        let mut products = parse_products(&first);
        let rest: Vec<String> = (2..=pages).map(page_url).collect();
        let plan = Plan::new(PRODUCT_PAGES_AT_ONCE, "product-list");
        let fetch = |url: &String| self.client.fetch(url);
        fan_out(rest, fetch, &plan, |outcomes| {
            Self::rest_of_list(outcomes, &mut products)
        })?;
        if products.is_empty() {
            return Err(SourceError::Layout(format!(
                "no products found on {PRODUCTS_URL}; the site layout may have changed"
            )));
        }
        tracing::info!(target: TARGET, "found {} products on {pages} pages", products.len());
        Ok(products)
    }

    fn fetch_details(&self, link: &str) -> Result<ProductDetails, SourceError> {
        let details = parse_product_page(&self.client.fetch(link)?, link);
        tracing::info!(
            target: TARGET,
            "product page {link}: {} pictures, {} facts, {} lines of text",
            details.pictures.len(),
            details.facts.len(),
            details.lead.len()
        );
        Ok(details)
    }
}
