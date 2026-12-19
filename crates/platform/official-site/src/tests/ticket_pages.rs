/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:21.231065
+ Revised: 	2026/12/15 19:25:17.809298
*/

//! `tests/adapters/test_ticket_pages.py`: organizers' pages read through a local stand-in (as their proxy, so
//! `http://tickets.test/...` and Eventbrite's addresses are served without leaving the computer).

use super::logged::all_records;
use super::server::{Answer, Seen, Server};
use crate::ticket_pages::HttpTicketPages;
use bounty_board_core::log_capture::logs_at;
use bounty_board_http::BROWSER_USER_AGENT;
use bounty_board_products::{TicketPage, TicketPageError, TicketPages};
use std::net::TcpListener;
use std::time::Duration;

pub(super) const URL: &str = "http://tickets.test/regional";

pub(super) const HUMANITIX: &str = r#"<script type="application/ld+json">
{"@type":"Event","name":"Championship 2026 MELBOURNE Regional",
 "offers":[{"@type":"Offer","name":"Regionals Competitor Entry","price":65,"priceCurrency":"AUD"},
           {"@type":"Offer","name":"Spectator","price":0,"priceCurrency":"AUD"}]}
</script><p>Get Tickets</p>"#;
pub(super) const EVENTBRITE: &str = r#"<script type="application/ld+json">[{"@type":"Event","name":"One Piece Offline Regional - Knoxville",
 "offers":[{"@type":"AggregateOffer","lowPrice":"37.0","highPrice":"37.0","priceCurrency":"USD"}]}]</script>"#;

/// Every page asked for, by its full address, answered by `answer`.
pub(super) fn sites(answer: impl Fn(&str) -> Answer + Send + Sync + 'static) -> Server {
    Server::start(move |seen: &Seen| answer(&format!("http://{}{}", seen.host, seen.target)))
}

pub(super) fn pages(server: &Server) -> HttpTicketPages {
    HttpTicketPages::new(server.proxied())
}

/// What the ticket pages logged (`level`, message), from what `logs_at` captured: Python's records of the
/// `bounty_board.adapters.ticket_pages` logger.
pub(super) fn records(logged: &str) -> Vec<(String, String)> {
    all_records(logged)
        .into_iter()
        .filter(|record| record.target == "bounty_board::ticket_pages")
        .map(|record| (record.level, record.message))
        .collect()
}

pub(super) fn levels(logged: &str) -> Vec<String> {
    records(logged)
        .into_iter()
        .map(|(level, _)| level)
        .collect()
}

pub(super) fn read(
    pages: &HttpTicketPages,
    url: &str,
) -> (Result<TicketPage, TicketPageError>, String) {
    logs_at(tracing::Level::INFO, || pages.read(url))
}

pub(super) fn error_text(found: &Result<TicketPage, TicketPageError>) -> String {
    found
        .as_ref()
        .err()
        .map(ToString::to_string)
        .unwrap_or_default()
}

#[test]
fn test_reads_visible_text_and_declared_currency() {
    let body =
        r#"<script>{"currency":"BRL"}</script><p>Inscrição: 75,00</p><script>var x="€9";</script>"#;
    let server = sites(move |_| Answer::page(body));
    let page = pages(&server).read(URL).unwrap_or_default();
    assert_eq!(
        (page.text.as_str(), page.currency.as_str()),
        ("Inscrição: 75,00", "BRL")
    );
    let seen = server.seen();
    assert_eq!(
        seen[0].header("user-agent").as_deref(),
        Some(BROWSER_USER_AGENT)
    );
    assert_eq!(seen[0].header("accept-language").as_deref(), Some("en"));
}

#[test]
fn test_follows_redirects() {
    let server = sites(|url| match url {
        URL => Answer::status(302).header("location", "http://tickets.test/final"),
        _ => Answer::page("Price €38"),
    });
    assert_eq!(
        pages(&server)
            .read(URL)
            .map(|page| page.text)
            .ok()
            .as_deref(),
        Some("Price €38")
    );
}

#[test]
fn test_http_errors_become_ticket_page_errors() {
    for status in [403, 500] {
        let server = sites(move |_| Answer::status(status));
        let found = pages(&server).read(URL);
        assert!(
            error_text(&found).contains("tickets.test"),
            "{status}: {found:?}"
        );
    }
}

/// A connection nobody answers: a port just freed.
fn closed_url(path: &str) -> String {
    let address = TcpListener::bind("127.0.0.1:0").and_then(|listener| listener.local_addr());
    format!(
        "http://{}{path}",
        address.unwrap_or_else(|error| panic!("{error}"))
    )
}

#[test]
fn test_network_errors_become_ticket_page_errors() {
    let server = sites(|_| Answer::status(200));
    assert!(
        HttpTicketPages::new(server.client())
            .read(&closed_url("/regional"))
            .is_err()
    );
}

#[test]
fn test_blocked_page_logs_one_line_with_the_status() {
    let server = sites(|_| Answer::status(403));
    let (found, logged) = read(&pages(&server), URL);
    assert!(error_text(&found).contains("HTTP 403 Forbidden"));
    let expected = (
        "WARN".to_owned(),
        format!("ticket page {URL} unavailable: HTTP 403 Forbidden"),
    );
    assert_eq!(records(&logged), [expected]);
}

#[test]
fn test_bot_wall_is_logged_at_info_not_as_a_fault() {
    for (header, wall) in [("X-DataDome", "DataDome"), ("cf-mitigated", "Cloudflare")] {
        let server = sites(move |_| Answer::status(403).header(header, "protected"));
        let (found, logged) = read(&pages(&server), URL);
        assert!(error_text(&found).contains("HTTP 403 Forbidden"));
        let message = format!(
            "ticket page {URL} refuses scripted visitors ({wall} bot wall): HTTP 403 Forbidden"
        );
        assert_eq!(records(&logged), [("INFO".to_owned(), message)]);
    }
}

#[test]
fn test_bot_wall_header_on_other_status_is_still_a_fault() {
    let server = sites(|_| Answer::status(500).header("X-DataDome", "protected"));
    let (found, logged) = read(&pages(&server), URL);
    assert!(found.is_err());
    assert_eq!(levels(&logged), ["WARN"]);
}

#[test]
fn test_bot_wall_on_linked_eventbrite_page_keeps_the_organizer_page() {
    let server = sites(|url| match url {
        URL => Answer::page(r#"<a href="http://www.eventbrite.com/e/regional-1">Tickets €20</a>"#),
        _ => Answer::status(403).header("X-DataDome", "protected"),
    });
    let (found, logged) = read(&pages(&server), URL);
    assert_eq!(
        found.map(|page| page.text).ok().as_deref(),
        Some("Tickets €20")
    );
    assert_eq!(levels(&logged), ["INFO"]);
}

/// Python's fake transport raised `ConnectTimeout("slow")`; here a server that takes the connection and never
/// answers runs out a short timeout, and the log line names that timeout exactly.
#[test]
fn test_network_error_log_names_the_error() {
    let silent = TcpListener::bind("127.0.0.1:0").unwrap_or_else(|error| panic!("{error}"));
    let address = silent
        .local_addr()
        .unwrap_or_else(|error| panic!("{error}"));
    let url = format!("http://{address}/regional");
    let server = sites(|_| Answer::status(200));
    let quick = HttpTicketPages::new(server.client()).with_timeout(Duration::from_millis(300));
    let (found, logged) = read(&quick, &url);
    assert_eq!(error_text(&found), format!("{url}: Timeout: per read"));
    let expected = (
        "WARN".to_owned(),
        format!("ticket page {url} unavailable: Timeout: per read"),
    );
    assert_eq!(records(&logged), [expected]);
    drop(silent);
}

#[test]
fn unit_the_timeout_can_be_set() {
    let server = sites(|_| {
        std::thread::sleep(Duration::from_millis(400));
        Answer::page("Price €38")
    });
    let slow = HttpTicketPages::new(server.proxied()).with_timeout(Duration::from_millis(100));
    assert!(slow.read(URL).is_err());
    let patient = HttpTicketPages::new(server.proxied()).with_timeout(Duration::from_secs(5));
    assert_eq!(
        patient.read(URL).map(|page| page.text).ok().as_deref(),
        Some("Price €38")
    );
}

/// httpx's `raise_for_status` fails every final answer outside 2xx, not only 4xx and 5xx.
#[test]
fn regression_a_final_answer_outside_2xx_is_an_error() {
    let server = sites(|_| Answer::status(304).body(b"not the page"));
    let (found, logged) = read(&pages(&server), URL);
    let line = "HTTP 304 Not Modified";
    assert_eq!(error_text(&found), format!("{URL}: {line}"));
    let expected = (
        "WARN".to_owned(),
        format!("ticket page {URL} unavailable: {line}"),
    );
    assert_eq!(records(&logged), [expected]);
}

/// A redirect with nowhere to go is no page either, named by its status as httpx's `raise_for_status` named it
/// (`HTTP 302 Found`); the HTTP client failed it as a request, in its own words (`Request: the request failed`).
#[test]
fn regression_a_redirect_without_a_location_is_an_error() {
    let server = sites(|_| Answer::status(302).body(b"not the page"));
    let (found, logged) = read(&pages(&server), URL);
    let line = "HTTP 302 Found";
    assert_eq!(error_text(&found), format!("{URL}: {line}"));
    let expected = (
        "WARN".to_owned(),
        format!("ticket page {URL} unavailable: {line}"),
    );
    assert_eq!(records(&logged), [expected]);
}

#[test]
fn test_structured_offers_come_first_in_the_text() {
    let server = sites(|_| Answer::page(HUMANITIX));
    let text = pages(&server)
        .read(URL)
        .map(|page| page.text)
        .unwrap_or_default();
    assert_eq!(
        text.lines().next(),
        Some("Regionals Competitor Entry Price: 65 AUD")
    );
}

#[test]
fn test_linked_eventbrite_pages_are_read_when_the_page_has_no_offers() {
    let linked = "http://www.eventbrite.com/e/one-piece-offline-regional-knoxville-tn-tickets-1";
    let server = sites(move |url| match url {
        URL => Answer::page(&format!(
            r#"<a href="{linked}">Click Here</a><a href="{linked}">again</a>"#
        )),
        _ => Answer::page(EVENTBRITE),
    });
    let text = pages(&server)
        .read(URL)
        .map(|page| page.text)
        .unwrap_or_default();
    assert_eq!(
        text.lines().next(),
        Some("One Piece Offline Regional - Knoxville Price: 37.0 USD")
    );
    // duplicate links are read once
    assert_eq!(
        server.count("/e/one-piece-offline-regional-knoxville-tn-tickets-1"),
        1
    );
}

#[test]
fn test_an_unreachable_linked_page_is_skipped() {
    let linked = "http://www.eventbrite.com/e/gone-1";
    let server = sites(move |url| match url {
        URL => Answer::page(&format!(r#"<a href="{linked}">x</a><p>Price €30</p>"#)),
        _ => Answer::status(404),
    });
    // inline link text runs into the next line's text
    let text = pages(&server).read(URL).map(|page| page.text).ok();
    assert_eq!(text.as_deref(), Some("x Price €30"));
}

#[test]
fn test_links_are_not_followed_when_the_page_has_its_own_offers() {
    let page = format!(r#"{HUMANITIX}<a href="http://www.eventbrite.com/e/other-2">x</a>"#);
    let server = sites(move |_| Answer::page(&page));
    assert!(pages(&server).read(URL).is_ok());
    assert_eq!(server.count("/e/other-2"), 0);
}

/// An organizer link with a control character stopped the price lookup.
#[test]
fn regression_an_address_httpx_cannot_parse_is_a_ticket_page_error() {
    let server = sites(|_| Answer::status(200));
    assert!(pages(&server).read("https://tickets.test/a\x00b").is_err());
    assert!(server.seen().is_empty());
}
