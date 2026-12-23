/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.451322
+ Revised: 	2026/12/16 03:56:14.289367
*/

//! `tests/adapters/test_live_page_window.py`: the hidden page reader against a real Tixr page behind its bot wall.
//! Live: run only at the release gate, through Tor or a proxy (`ALL_PROXY`, as the app reads it), with
//! `cargo test -p bounty-board-sign-in -- --ignored live`. The page window itself goes out directly (WebView2 takes
//! no proxy here), so the release gate runs it on a machine where that is allowed.

use super::real_windows::window_program;
use crate::{PageWindow, ReaderOptions};
use bounty_board_core::log_capture::logs_at;
use bounty_board_events::ports::EventSource;
use bounty_board_http::{Client, Route};
use bounty_board_official_site::{Browser, HttpTicketPages, OfficialSite, SiteClient, offer_lines};
use bounty_board_products::TicketPages;
use std::sync::Arc;

fn client() -> Client {
    Client::new(&Route::Environment).unwrap_or_else(|error| panic!("{error}"))
}

/// A Tixr Regional's page the official site links; `None` when it links none right now.
fn tixr_url() -> Option<String> {
    let site = OfficialSite::new(SiteClient::new(client()));
    let pages = site
        .fetch_event_pages()
        .unwrap_or_else(|error| panic!("{error}"));
    site.tournament_pages(&pages).iter().find_map(|url| {
        let found = site
            .fetch_regionals(url)
            .unwrap_or_else(|error| panic!("{url}: {error}"));
        found
            .regionals
            .into_iter()
            .map(|r| r.link)
            .find(|link| link.contains("tixr.com/"))
    })
}

fn window(folder: &tempfile::TempDir) -> PageWindow {
    let program = window_program();
    PageWindow::new(
        Arc::new(move || vec![program.clone(), crate::child::READ_PAGE.to_owned()]),
        folder.path().join("profile"),
        folder.path().join("page-window.log"),
    )
    .with_options(ReaderOptions::default())
}

#[test]
#[ignore = "live: needs the network; release gate only"]
fn test_tixr_still_refuses_plain_http_and_the_page_window_gets_through() {
    let Some(url) = tixr_url() else {
        eprintln!("the official site links no Tixr Regional right now");
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    let window = Arc::new(window(&folder));
    let pages = HttpTicketPages::new(client()).with_browser(Arc::clone(&window) as _);
    let (page, logged) = logs_at(tracing::Level::INFO, || pages.read(&url));
    window.close();
    let page = page.unwrap_or_else(|error| panic!("{error:?}"));
    assert!(logged.contains("DataDome bot wall"), "{logged}");
    assert!(
        logged.contains(&format!("read {url} in the page window")),
        "{logged}"
    );
    assert!(page.text.contains("Tixr") && !page.text.to_lowercase().contains("captcha"));
}

#[test]
#[ignore = "live: needs the network; release gate only"]
fn test_the_page_window_returns_the_event_data() {
    let Some(url) = tixr_url() else {
        eprintln!("the official site links no Tixr Regional right now");
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    let window = window(&folder);
    let html = window.read(&url).unwrap_or_else(|error| panic!("{error}"));
    window.close();
    assert!(html.contains(r#""@type": "Event""#) || html.contains(r#""@type":"Event""#));
    // offers may be empty while Tixr lists no tickets
    let _offers: Vec<String> = offer_lines(&html);
}
