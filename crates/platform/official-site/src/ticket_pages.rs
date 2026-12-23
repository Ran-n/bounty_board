/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:22.003376
+ Revised: 	2026/12/21 14:16:46.793796
*/

//! `TicketPages` over plain HTTP: downloads an organizer's registration page and returns its visible text plus the
//! currency the shop declares.
//!
//! Shops that publish schema.org offers (Humanitix, Eventbrite) are read from that data: each offer becomes a line
//! "<name> Price: <amount> <currency>" in front of the page text. An organizer page without offers that links to
//! an Eventbrite event (PPG's pages do) has up to [`MAX_FOLLOWED`] of those read too.
//!
//! Pages that build their price with JavaScript (Weeztix, SangSang, Weezevent widgets) yield no price. Shops behind
//! a bot wall (Tixr uses DataDome) refuse every scripted visitor on purpose; that is logged at INFO, not as a
//! fault, and the page is read again in the hidden [`Browser`] window, which the wall lets through. Without one,
//! those Regionals get no price.

use crate::html_text::{compiled, visible_text};
use crate::offers::offer_lines;
use bounty_board_core::pricing::page_currency;
use bounty_board_http::{BROWSER_USER_AGENT, Client, Request, Timeouts, safe_url, status_line};
use bounty_board_products::{TicketPage, TicketPageError, TicketPages};
use regex::Regex;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

const TARGET: &str = "bounty_board::ticket_pages";

/// How long each step of reading a ticket page may take.
pub const TIMEOUT: Duration = Duration::from_secs(10);
/// Linked Eventbrite pages read at most for one organizer page.
pub const MAX_FOLLOWED: usize = 2;

static LINKED_TICKETS: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"https?://(?:www\.)?eventbrite\.[a-z.]+/e/[\w-]+"));
/// The headers a bot wall's refusal carries, and the wall's name.
const BOT_WALL_HEADERS: [(&str, &str); 2] =
    [("x-datadome", "DataDome"), ("cf-mitigated", "Cloudflare")];

/// The page window could not read the page; the detail is for the log.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct BrowserError(pub String);

/// A real browser engine that reads a page past a bot wall (the hidden page window, built by sign-in).
pub trait Browser: Send + Sync {
    /// The page's HTML.
    fn read(&self, url: &str) -> Result<String, BrowserError>;
}

/// Why a page gave no text: the failure in a few words, and the bot wall that refused it, if one did.
struct Refusal {
    reason: String,
    wall: Option<&'static str>,
}

/// Ticket pages read over HTTP, with a browser for the ones behind a bot wall.
#[derive(Clone)]
pub struct HttpTicketPages {
    client: Client,
    timeout: Duration,
    browser: Option<Arc<dyn Browser>>,
}

impl HttpTicketPages {
    pub fn new(client: Client) -> Self {
        Self {
            client,
            timeout: TIMEOUT,
            browser: None,
        }
    }

    /// The same reader, giving each step of a request `timeout` instead of [`TIMEOUT`].
    pub fn with_timeout(self, timeout: Duration) -> Self {
        Self { timeout, ..self }
    }

    /// The same reader, sending pages behind a bot wall to `browser`.
    pub fn with_browser(self, browser: Arc<dyn Browser>) -> Self {
        Self {
            browser: Some(browser),
            ..self
        }
    }

    /// Where pages behind a bot wall go, if anywhere.
    pub fn browser(&self) -> Option<&Arc<dyn Browser>> {
        self.browser.as_ref()
    }

    fn get(&self, url: &str) -> Result<String, TicketPageError> {
        let request = Request::get(url)
            .header("user-agent", BROWSER_USER_AGENT)
            .header("accept-language", "en")
            .timeouts(Timeouts::all(self.timeout))
            .follow_redirects();
        let refusal = match self.client.send(&request) {
            // any final answer outside 2xx fails, as httpx's `raise_for_status` (a 304, a 3xx with no Location)
            Ok(answer) if (200..300).contains(&answer.status()) => return Ok(answer.text()),
            Ok(answer) => Refusal {
                reason: status_line(answer.status()),
                wall: (answer.status() == 403)
                    .then(|| {
                        BOT_WALL_HEADERS
                            .iter()
                            .find(|(header, _)| answer.header(header).is_some())
                            .map(|(_, wall)| *wall)
                    })
                    .flatten(),
            },
            Err(error) => Refusal {
                reason: error.reason().to_string(),
                wall: None,
            },
        };
        self.refused(url, &refusal)
    }

    fn refused(&self, url: &str, refusal: &Refusal) -> Result<String, TicketPageError> {
        let (shown, reason) = (safe_url(url), &refusal.reason);
        let Some(wall) = refusal.wall else {
            tracing::warn!(target: TARGET, "ticket page {shown} unavailable: {reason}");
            return Err(TicketPageError(format!("{shown}: {reason}")));
        };
        tracing::info!(
            target: TARGET,
            "ticket page {shown} refuses scripted visitors ({wall} bot wall): {reason}"
        );
        let Some(browser) = &self.browser else {
            return Err(TicketPageError(format!("{shown}: {reason}")));
        };
        browser.read(url).map_err(|error| {
            tracing::warn!(target: TARGET, "ticket page {shown} unavailable in the page window: {error}");
            TicketPageError(format!("{shown}: {error}"))
        })
    }

    /// The offers and currency of the Eventbrite pages an organizer page links to (each once, the first few).
    fn linked(&self, page: &str, offers: &mut Vec<String>, currency: &mut String) {
        let mut links: Vec<&str> = Vec::new();
        for link in LINKED_TICKETS.find_iter(page).map(|found| found.as_str()) {
            if !links.contains(&link) {
                links.push(link);
            }
        }
        for link in links.into_iter().take(MAX_FOLLOWED) {
            // a failure is logged by `get`; the organizer page alone may still show a price
            let Ok(linked) = self.get(link) else {
                continue;
            };
            offers.extend(offer_lines(&linked));
            if currency.is_empty() {
                *currency = page_currency(&linked);
            }
        }
    }
}

impl TicketPages for HttpTicketPages {
    fn read(&self, url: &str) -> Result<TicketPage, TicketPageError> {
        let page = self.get(url)?;
        let (mut offers, mut currency) = (offer_lines(&page), page_currency(&page));
        if offers.is_empty() {
            self.linked(&page, &mut offers, &mut currency);
        }
        offers.push(visible_text(&page));
        Ok(TicketPage {
            text: offers.join("\n"),
            currency,
        })
    }
}
