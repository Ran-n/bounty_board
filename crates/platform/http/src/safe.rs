/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.817131
+ Revised: 	2026/12/15 12:07:52.817131
*/

//! Addresses and failures in words fit for log lines and error messages (the Python app's
//! `adapters/http_errors.py`): those end up in log files shipped with diagnostics, in the database and on
//! screen, so they never show a query, a fragment or user info.

use ureq::http::StatusCode;

/// How an address that can't be read at all (a scraped link with a control character) is shown.
pub const UNREADABLE_URL: &str = "<unreadable address>";

/// `url` without its query string, fragment and user info, with `?…` when a query or fragment was dropped:
/// queries carry the user's coordinates and tokens, and `user:password@` is a credential. An address that can't
/// be read is shown as [`UNREADABLE_URL`].
pub fn safe_url(url: &str) -> String {
    if url.chars().any(char::is_control) {
        return UNREADABLE_URL.to_owned();
    }
    let Ok(mut parsed) = url::Url::parse(url) else {
        return UNREADABLE_URL.to_owned();
    };
    let hidden = parsed.query().is_some_and(|query| !query.is_empty())
        || parsed
            .fragment()
            .is_some_and(|fragment| !fragment.is_empty());
    parsed.set_query(None);
    parsed.set_fragment(None);
    if !parsed.username().is_empty() || parsed.password().is_some() {
        // An address with user info has a host, so neither can be refused.
        let cleared = parsed
            .set_username("")
            .and_then(|()| parsed.set_password(None));
        debug_assert!(cleared.is_ok(), "user info cleared");
    }
    let mut shown = parsed.to_string();
    if hidden {
        shown.push_str("?…");
    }
    shown
}

/// An answer's status on one line: `HTTP 404 Not Found`.
pub fn status_line(status: u16) -> String {
    let reason = StatusCode::from_u16(status)
        .ok()
        .and_then(|code| code.canonical_reason());
    match reason {
        Some(reason) => format!("HTTP {status} {reason}"),
        None => format!("HTTP {status}"),
    }
}

/// A failed request in one line: the kind of fault and a few words, never an address or a header (some of the
/// client's own texts quote the URL).
pub fn one_line(error: &ureq::Error) -> String {
    match error {
        ureq::Error::StatusCode(status) => status_line(*status),
        ureq::Error::Timeout(which) => format!("Timeout: {which}"),
        ureq::Error::HostNotFound => "HostNotFound: the server couldn't be found".to_owned(),
        ureq::Error::ConnectionFailed => "ConnectionFailed: the connection failed".to_owned(),
        ureq::Error::Io(error) => format!("Io: {}", error.kind()),
        ureq::Error::BodyExceedsLimit(limit) => {
            format!("BodyExceedsLimit: the answer is over {limit} bytes")
        }
        ureq::Error::Tls(_) => "Tls: the secure connection failed".to_owned(),
        ureq::Error::BadUri(_) => "BadUri: the address can't be read".to_owned(),
        ureq::Error::Http(_) => "Http: the request can't be built".to_owned(),
        ureq::Error::InvalidProxyUrl => {
            "InvalidProxyUrl: the proxy address can't be read".to_owned()
        }
        ureq::Error::ConnectProxyFailed(_) => {
            "ConnectProxyFailed: the proxy refused the connection".to_owned()
        }
        ureq::Error::TooManyRedirects | ureq::Error::RedirectFailed => {
            "Redirect: the redirects didn't lead to an answer".to_owned()
        }
        _ => "Request: the request failed".to_owned(),
    }
}
