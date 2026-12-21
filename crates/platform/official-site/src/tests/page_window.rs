/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:20.536079
+ Revised: 	2026/12/21 14:16:46.762313
*/

//! `tests/adapters/test_ticket_pages.py`, the page window: pages behind a bot wall read in a real browser.

use super::logged::all_records;
use super::ticket_pages::{EVENTBRITE, HUMANITIX, URL, error_text, levels, pages, read, sites};
use crate::ticket_pages::{Browser, BrowserError};
use bounty_board_http::testing::{Reply, Server};
use bounty_board_products::TicketPages;
use std::sync::{Arc, Mutex, PoisonError};

/// The page window: `pages` maps a URL to its HTML; any other URL fails.
#[derive(Default)]
struct FakeBrowser {
    pages: Mutex<Vec<(String, String)>>,
    read_urls: Mutex<Vec<String>>,
}

impl FakeBrowser {
    fn with(url: &str, html: &str) -> Arc<Self> {
        let browser = Self::default();
        browser
            .pages
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((url.to_owned(), html.to_owned()));
        Arc::new(browser)
    }

    fn read_urls(&self) -> Vec<String> {
        self.read_urls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Browser for FakeBrowser {
    fn read(&self, url: &str) -> Result<String, BrowserError> {
        self.read_urls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(url.to_owned());
        let pages = self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        pages
            .iter()
            .find(|(known, _)| known == url)
            .map(|(_, html)| html.clone())
            .ok_or_else(|| {
                BrowserError("still behind the bot wall's challenge after 30 s".to_owned())
            })
    }
}

fn walled() -> Server {
    sites(|_| Reply::status(403).header("X-DataDome", "protected"))
}

#[test]
fn test_a_page_behind_a_bot_wall_is_read_in_the_page_window() {
    let (server, browser) = (walled(), FakeBrowser::with(URL, HUMANITIX));
    let reader = pages(&server).with_browser(browser.clone());
    let (found, logged) = read(&reader, URL);
    let text = found.map(|page| page.text).unwrap_or_default();
    assert_eq!(
        text.lines().next(),
        Some("Regionals Competitor Entry Price: 65 AUD")
    );
    assert_eq!(browser.read_urls(), [URL]);
    assert_eq!(levels(&logged), ["INFO"]);
}

#[test]
fn test_a_page_the_window_cannot_read_either_is_a_warning() {
    let (server, browser) = (walled(), Arc::new(FakeBrowser::default()));
    let (found, logged) = read(&pages(&server).with_browser(browser), URL);
    assert!(error_text(&found).contains("challenge"));
    // every logger's warnings, as Python's `caplog.records`
    let warnings: Vec<String> = all_records(&logged)
        .into_iter()
        .filter(|record| record.level == "WARN")
        .map(|record| record.message)
        .collect();
    let expected = format!(
        "ticket page {URL} unavailable in the page window: still behind the bot wall's challenge after 30 s"
    );
    assert_eq!(warnings, [expected]);
}

#[test]
fn test_only_a_bot_wall_sends_the_page_to_the_window() {
    let answers: [fn() -> Reply; 2] = [
        || Reply::status(403),
        || Reply::status(500).header("X-DataDome", "x"),
    ];
    for answer in answers {
        let server = sites(move |_| answer());
        let browser = FakeBrowser::with(URL, HUMANITIX);
        assert!(
            pages(&server)
                .with_browser(browser.clone())
                .read(URL)
                .is_err()
        );
        assert!(browser.read_urls().is_empty());
    }
}

#[test]
fn test_a_linked_page_behind_a_bot_wall_is_read_in_the_window_too() {
    let linked = "http://www.eventbrite.com/e/regional-1";
    let server = sites(move |url| match url {
        URL => Reply::page(&format!(r#"<a href="{linked}">Tickets</a>"#)),
        _ => Reply::status(403).header("X-DataDome", "protected"),
    });
    let reader = pages(&server).with_browser(FakeBrowser::with(linked, EVENTBRITE));
    let text = reader.read(URL).map(|page| page.text).unwrap_or_default();
    assert_eq!(
        text.lines().next(),
        Some("One Piece Offline Regional - Knoxville Price: 37.0 USD")
    );
}

#[test]
fn unit_the_reader_says_which_browser_it_sends_walled_pages_to() {
    let server = walled();
    assert!(pages(&server).browser().is_none());
    let browser: Arc<dyn Browser> = FakeBrowser::with(URL, HUMANITIX);
    let reader = pages(&server).with_browser(browser.clone());
    assert!(
        reader
            .browser()
            .is_some_and(|given| Arc::ptr_eq(given, &browser))
    );
}
