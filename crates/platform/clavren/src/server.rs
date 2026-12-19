/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:44.469210
+ Revised: 	2026/12/15 16:30:04.326820
*/

//! Clavren's application API over HTTPS (`../clavren/docs/api.md`, "Application API"). A plain `http://`
//! address is refused unless it is this computer, because the key travels in the activation.

use bounty_board_http::{Client, LICENCE_USER_AGENT, Method, Request, Timeouts};
use bounty_board_licence::{LicenceServer, ServerAnswer, ServerUnreachable};
use serde_json::Value;
use std::time::Duration;
use url::{Host, Url};

/// The licence server.
pub const LICENCE_SERVER: &str = "https://clavren.breren.com";
/// How long each step of a request may take.
pub const TIMEOUT: Duration = Duration::from_secs(15);
/// The hosts that may be reached over plain `http://`: this computer.
pub const LOCAL_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "::1"];

/// A licence server address that isn't HTTPS (nor this computer).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the licence server must be reached over HTTPS: {0}")]
pub struct NotHttps(pub String);

/// Clavren over HTTPS.
pub struct HttpLicenceServer {
    http: Client,
    base: String,
    timeout: Duration,
}

/// Whether `base_url` may carry a licence key: HTTPS, or plain HTTP to this computer.
fn safe_to_send(base_url: &str) -> bool {
    let Ok(url) = Url::parse(base_url) else {
        return false;
    };
    let local = url.host().is_some_and(|host| {
        let name = match host {
            Host::Domain(name) => name.to_lowercase(),
            Host::Ipv4(address) => address.to_string(),
            Host::Ipv6(address) => address.to_string(),
        };
        LOCAL_HOSTS.contains(&name.as_str())
    });
    url.scheme() == "https" || (url.scheme() == "http" && local)
}

impl HttpLicenceServer {
    pub fn new(http: Client, base_url: &str) -> Result<Self, NotHttps> {
        if !safe_to_send(base_url) {
            return Err(NotHttps(base_url.to_owned()));
        }
        Ok(Self {
            http,
            base: base_url.trim_end_matches('/').to_owned(),
            timeout: TIMEOUT,
        })
    }

    /// The same server with each step of a request limited to `timeout`.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

/// The most digits Python's `int()` reads (`sys.get_int_max_str_digits`).
const MAX_INT_DIGITS: usize = 4300;

/// `Retry-After` in seconds, when it is a whole number of them; one past 64 bits is the most there is (the
/// licence takes any wait past Python's longest as the Python app does).
///
/// # Panics
/// When it has more digits than Python's `int()` reads: the Python app's `post` raises `ValueError` there, out of
/// the request, an unexpected failure.
fn retry_after(header: Option<&str>) -> Option<u64> {
    let header = header?;
    let digits = !header.is_empty() && header.bytes().all(|byte| byte.is_ascii_digit());
    assert!(
        !digits || header.len() <= MAX_INT_DIGITS,
        "Exceeds the limit ({MAX_INT_DIGITS} digits) for integer string conversion: value has {} digits; use \
         sys.set_int_max_str_digits() to increase the limit",
        header.len()
    );
    digits.then(|| header.parse().unwrap_or(u64::MAX))
}

impl LicenceServer for HttpLicenceServer {
    /// # Panics
    /// On a `Retry-After` of more digits than Python's `int()` reads, as the Python app raises there.
    fn post(&self, path: &str, body: &Value) -> Result<ServerAnswer, ServerUnreachable> {
        let url = format!("{}{path}", self.base);
        let request = Request::new(Method::Post, url)
            .header("user-agent", LICENCE_USER_AGENT)
            .body("application/json", body.to_string())
            .timeouts(Timeouts::all(self.timeout));
        let response = self
            .http
            .send(&request)
            .map_err(|error| ServerUnreachable(error.to_string()))?;
        Ok(ServerAnswer {
            status: response.status(),
            body: ServerAnswer::body_from(response.bytes()),
            retry_after: retry_after(response.header("retry-after")),
        })
    }
}
