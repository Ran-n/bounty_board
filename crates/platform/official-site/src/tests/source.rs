/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:21.012538
+ Revised: 	2026/12/15 19:25:18.262379
*/

//! `tests/adapters/official_site/test_source.py`: the site read from a local stand-in serving the saved pages.

use super::fixtures::fixture_html;
use super::logged::messages;
use super::server::{Answer, Seen, Server};
use crate::parser::EVENTS_URL;
use crate::python_json::texts_repr;
use crate::source::{OfficialSite, SiteClient};
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_events::ports::EventSource;
use bounty_board_http::Client;
use std::net::TcpListener;

pub(super) const REG_URL: &str =
    "https://en.onepiece-cardgame.com/events/regional-season2-26-27.html";
const REG_PATH: &str = "/events/regional-season2-26-27.html";

/// The site, its pages fetched from `server`.
pub(super) fn site_on(server: &Server) -> OfficialSite {
    OfficialSite::new(SiteClient::from_origin(server.client(), &server.origin()))
}

/// A stand-in answering every page with `answer`.
pub(super) fn serving(answer: impl Fn(&Seen) -> Answer + Send + Sync + 'static) -> Server {
    Server::start(answer)
}

#[test]
fn test_fetch_event_pages() {
    let server = serving(|_| Answer::page(fixture_html("events.html")));
    let site = site_on(&server);
    let pages = site.fetch_event_pages().unwrap_or_default();
    assert_eq!(pages.len(), 21);
    let picked = site.tournament_pages(&pages);
    assert_eq!(picked.len(), 16); // every page tagged "Tournament"
    assert!(picked.contains(&REG_URL.to_owned()));
    let treasure = "https://en.onepiece-cardgame.com/events/treasure-cup-dec-2026.html";
    assert!(picked.contains(&treasure.to_owned()));
    let party = "https://en.onepiece-cardgame.com/events/pirates-party-vol3-2026.html";
    assert!(!picked.contains(&party.to_owned()));
    assert_eq!(server.seen()[0].target, "/events/");
}

#[test]
fn test_empty_events_page_is_a_layout_error() {
    let server = serving(|_| Answer::page("<html>redesigned</html>"));
    let found = site_on(&server).fetch_event_pages();
    assert!(matches!(found, Err(SourceError::Layout(_))), "{found:?}");
}

#[test]
fn test_http_error_becomes_source_error() {
    let server = serving(|_| Answer::status(503));
    let found = site_on(&server).fetch_event_pages();
    assert!(
        matches!(found, Err(SourceError::Unreachable(_))),
        "{found:?}"
    );
}

#[test]
fn test_http_error_logs_one_line_with_the_status() {
    let server = serving(|_| Answer::status(503));
    let (found, logged) = logs_at(tracing::Level::WARN, || {
        site_on(&server).fetch_event_pages()
    });
    let error = found
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(error.contains("HTTP 503 Service Unavailable"), "{error}");
    let line = format!(
        "fetching {} failed: HTTP 503 Service Unavailable",
        server.url("/events/")
    );
    assert!(messages(&logged).contains(&line), "{logged}");
}

/// httpx's `raise_for_status` fails every final answer outside 2xx: a redirect with nowhere to go, or a 304, is
/// no page (the HTTP client gave the first as a failed request, and the second as the page).
#[test]
fn regression_a_final_answer_outside_2xx_is_no_page() {
    for (status, line) in [(302, "HTTP 302 Found"), (304, "HTTP 304 Not Modified")] {
        let server = serving(move |_| Answer::status(status).body(b"not the page"));
        let found = site_on(&server).fetch_event_pages();
        let expected = format!("{}: {line}", server.url("/events/"));
        assert!(
            matches!(&found, Err(SourceError::Unreachable(error)) if *error == expected),
            "{found:?}"
        );
    }
}

#[test]
fn test_a_page_that_is_gone_is_a_missing_page() {
    let server = serving(|_| Answer::status(404));
    let found = site_on(&server).fetch_regionals(REG_URL);
    assert!(matches!(found, Err(SourceError::Missing(_))), "{found:?}");
}

#[test]
fn test_other_http_errors_are_not_missing_pages() {
    let server = serving(|_| Answer::status(503));
    let found = site_on(&server).fetch_event_pages();
    assert!(found.is_err() && !matches!(found, Err(SourceError::Missing(_))));
}

#[test]
fn test_network_failure_becomes_source_error() {
    let closed = TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr());
    let origin = format!(
        "http://{}",
        closed.unwrap_or_else(|error| panic!("{error}"))
    );
    let client = Client::new(&bounty_board_http::Route::Direct)
        .unwrap_or_else(|error| panic!("{error}"))
        .with_pause(|_| {});
    let site = OfficialSite::new(SiteClient::from_origin(client, &origin));
    assert!(matches!(
        site.fetch_regionals(REG_URL),
        Err(SourceError::Unreachable(_))
    ));
}

#[test]
fn test_fetch_regionals_with_prizes() {
    let server = serving(|seen| match seen.target.as_str() {
        REG_PATH => Answer::page(fixture_html("regional.html")),
        _ => Answer::status(404),
    });
    let found = site_on(&server)
        .fetch_regionals(REG_URL)
        .unwrap_or_default();
    assert_eq!(found.regionals.len(), 37);
    assert_eq!(found.prizes[0].label, "Participation");
    assert_eq!(
        found.prizes.last().map(|t| t.label.as_str()),
        Some("Champion")
    );
    let caption = found.pictures.last().map(|p| p.caption.as_str());
    assert_eq!(caption, Some("Promotion Playmat -Regional 26-27 Champion"));
}

#[test]
fn test_fetch_locations() {
    let server = serving(|seen| match seen.target.as_str() {
        "/events/02_483.html" => Answer::page(fixture_html("convention.html")),
        _ => Answer::status(404),
    });
    let url = "https://en.onepiece-cardgame.com/events/02_483.html";
    let found = site_on(&server).fetch_locations(url).unwrap_or_default();
    assert_eq!(
        found,
        ["The Concourse Convention Center, Dubai Outlet Mall, Dubai, United Arab Emirates"]
    );
}

#[test]
fn test_fetch_locations_of_a_page_that_gives_none() {
    let server = serving(|_| Answer::page("<h3>Rules</h3>"));
    assert_eq!(
        site_on(&server).fetch_locations(REG_URL).ok(),
        Some(Vec::new())
    );
}

#[test]
fn test_fetch_locations_failure_becomes_source_error() {
    let server = serving(|_| Answer::status(500));
    assert!(site_on(&server).fetch_locations(REG_URL).is_err());
}

#[test]
fn test_fully_read_pages_miss_nothing() {
    let server = serving(|_| Answer::page(fixture_html("regional.html")));
    let found = site_on(&server)
        .fetch_regionals(REG_URL)
        .map(|page| page.missed);
    assert_eq!(found.ok(), Some(0));
}

#[test]
fn test_venues_in_an_unknown_layout_are_counted_as_missed() {
    let page = "<table><tr><td>Venue: Hall A, Essen, Germany</td></tr><tr><td>Venue: Hall B, Lyon, France</td></tr></table>";
    let server = serving(move |_| Answer::page(page));
    let found = site_on(&server)
        .fetch_regionals(REG_URL)
        .unwrap_or_default();
    assert!(found.regionals.is_empty() && found.missed == 2);
}

#[test]
fn test_events_url() {
    let server = serving(|_| Answer::status(404));
    assert_eq!(site_on(&server).events_url(), EVENTS_URL);
}

#[test]
fn unit_pages_off_the_site_are_fetched_where_they_are() {
    let server = serving(|_| Answer::page("<h3>Rules</h3>"));
    let site = site_on(&server);
    // An address that isn't the site's is fetched as it is (here the stand-in's own).
    let found = site.fetch_locations(&server.url("/elsewhere.html"));
    assert_eq!(found.ok(), Some(Vec::new()));
    assert_eq!(server.seen()[0].target, "/elsewhere.html");
}

#[test]
fn unit_each_page_read_is_logged_with_what_it_gave() {
    let server = serving(|seen| match seen.target.as_str() {
        REG_PATH => Answer::page(fixture_html("regional.html")),
        "/products/op18.html" => Answer::page(fixture_html("product_page.html")),
        _ => Answer::status(404),
    });
    let site = site_on(&server);
    let product = "https://en.onepiece-cardgame.com/products/op18.html";
    let ((regionals, details), logged) = logs_at(tracing::Level::INFO, || {
        (
            site.fetch_regionals(REG_URL),
            bounty_board_products::ports::ProductSource::fetch_details(&site, product),
        )
    });
    assert!(regionals.is_ok() && details.is_ok());
    assert!(
        logged.contains(&format!(
            "found 37 regionals and 10 prize tiers on {REG_URL}"
        )),
        "{logged}"
    );
    assert!(
        logged.contains(&format!(
            "product page {product}: 4 pictures, 3 facts, 4 lines of text"
        )),
        "{logged}"
    );
}

/// Python logs the locations with `%r`: `['a', "b's"]`, an empty list `[]`.
#[test]
fn unit_the_locations_are_logged_as_python_writes_a_list() {
    let server = serving(|seen| match seen.target.as_str() {
        "/one.html" => Answer::page(fixture_html("convention.html")),
        _ => Answer::page("<h3>Rules</h3>"),
    });
    let site = site_on(&server);
    let one = "['The Concourse Convention Center, Dubai Outlet Mall, Dubai, United Arab Emirates']";
    for (path, shown) in [("/one.html", one), ("/none.html", "[]")] {
        let url = server.url(path);
        let (found, logged) = logs_at(tracing::Level::INFO, || site.fetch_locations(&url));
        assert!(found.is_ok(), "{found:?}");
        let line = format!("locations of {url}: {shown}");
        assert!(messages(&logged).contains(&line), "{logged}");
    }
}

#[test]
fn unit_a_list_is_written_as_pythons_repr() {
    let texts = ["a".to_owned(), "b's".to_owned(), "c\"'d\n".to_owned()];
    assert_eq!(texts_repr(&texts), r#"['a', "b's", 'c"\'d\n']"#);
    assert_eq!(texts_repr(&[]), "[]");
}

#[test]
fn unit_a_site_client_reads_the_real_site_by_default() {
    let client =
        Client::new(&bounty_board_http::Route::Direct).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        OfficialSite::new(SiteClient::new(client)).events_url(),
        EVENTS_URL
    );
}
