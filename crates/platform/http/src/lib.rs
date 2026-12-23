/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:51.786860
+ Revised: 	2026/12/22 12:14:01.802137
*/

//! The one HTTP client every Bounty Board service uses (the Python app's `adapters/http_*.py` and the official
//! site's page fetch): how the app introduces itself, how long a request may take, how large an answer may be,
//! a second and third try for reads that failed for a moment, and the route out (direct, or through a proxy).
//!
//! - **Identity.** Every request carries [`USER_AGENT`] unless it names another ([`BROWSER_USER_AGENT`] for
//!   ticket shops, [`GEOCODER_USER_AGENT`] for Nominatim, [`LICENCE_USER_AGENT`] for Clavren).
//! - **Retries.** Only reads (GET, HEAD) are tried again, up to [`ATTEMPTS`] times, after a connection that could
//!   not be made, a timeout, or an answer of 429, 502, 503 or 504 ([`TRANSIENT_STATUSES`]); the waits double
//!   from [`BACKOFF`] and never pass [`MAX_WAIT`], or follow a 429's `Retry-After`. A write is sent once: one that
//!   failed after reaching the server may have happened, and so is a read sent [`Request::once`] (a picture
//!   download, asked once in the Python app). [`Stopper::stop`] ends every wait at shutdown and no read is tried
//!   again afterwards.
//! - **Answers.** Any status is an answer ([`Response::error_for_status`] turns 4xx and 5xx into an [`Error`]);
//!   bodies past the request's limit ([`DEFAULT_LIMIT`]) are refused; redirects are followed only when asked,
//!   as httpx follows them: a [`REDIRECT_STATUSES`] answer with a `Location`, at most [`MAX_REDIRECTS`] times;
//!   any other answer, a 3xx without a `Location` included, is the answer, with its status.
//! - **Privacy.** Errors and log lines show an address through [`safe_url`]: no query, fragment or user info,
//!   which carry the user's coordinates and tokens.
//! - **Route.** [`Route::Environment`] by default (the proxy variables, as the Python app); [`Route::Direct`]
//!   ignores them; [`Route::Proxy`] takes a `socks5h://`, `socks5://` or `http://`
//!   proxy address (with `socks5h` the proxy resolves the names, so the app makes no DNS lookups of its own).
//!   [`BrowserRoute`] gives the web windows the same way out as Chromium switches.
//!
//! Log lines go to the `bounty_board::http` target.

mod answer;
mod browser;
mod client;
mod error;
mod identity;
mod redirect;
mod request;
mod retry;
mod safe;
#[cfg(any(test, feature = "test-support"))]
pub mod testing;

pub use answer::{Response, Stream};
pub use browser::{BrowserProxy, BrowserRoute, NO_PROXY_VARIABLES, PROXY_VARIABLES};
pub use client::{Client, MAX_REDIRECTS, PAGE_TIMEOUT, Route};
pub use error::{Error, Reason};
pub use identity::{
    BROWSER_USER_AGENT, GEOCODER_USER_AGENT, LICENCE_USER_AGENT, USER_AGENT, VERSION,
};
pub use redirect::REDIRECT_STATUSES;
pub use request::{DEFAULT_LIMIT, Method, Request, Timeouts};
pub use retry::{ATTEMPTS, BACKOFF, MAX_WAIT, Stopper, TRANSIENT_STATUSES};
pub use safe::{UNREADABLE_URL, one_line, safe_url, status_line};

/// The log target of this crate.
const TARGET: &str = "bounty_board::http";

#[cfg(test)]
mod tests;
