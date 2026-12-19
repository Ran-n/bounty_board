/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.892848
+ Revised: 	2026/12/15 12:17:40.820534
*/

//! Failures on one line, and addresses without their secrets (the Python app's
//! `tests/adapters/test_http_errors.py` and the `safe_url` cases of `test_http_retry.py`).

use proptest::prelude::*;

use crate::{Error, Reason, UNREADABLE_URL, one_line, safe_url, status_line};

#[test]
fn test_status_errors_give_the_status_on_one_line() {
    assert_eq!(status_line(404), "HTTP 404 Not Found");
    assert_eq!(status_line(503), "HTTP 503 Service Unavailable");
    assert_eq!(status_line(599), "HTTP 599", "a status with no name");
    assert_eq!(
        one_line(&ureq::Error::StatusCode(404)),
        "HTTP 404 Not Found"
    );
    let error = Error::new("https://img.test/a.webp?k=1", Reason::Status(404));
    assert_eq!(
        error.to_string(),
        "https://img.test/a.webp?…: HTTP 404 Not Found"
    );
    assert!(error.is_missing() && error.reason() == &Reason::Status(404));
}

/// Each fault of the client and the line it reads as.
fn faults() -> Vec<(ureq::Error, &'static str)> {
    use ureq::Error as E;
    let io = std::io::Error::from(std::io::ErrorKind::ConnectionReset);
    vec![
        (E::Timeout(ureq::Timeout::Connect), "Timeout: connect"),
        (
            E::HostNotFound,
            "HostNotFound: the server couldn't be found",
        ),
        (
            E::ConnectionFailed,
            "ConnectionFailed: the connection failed",
        ),
        (E::Io(io), "Io: connection reset"),
        (
            E::BodyExceedsLimit(10),
            "BodyExceedsLimit: the answer is over 10 bytes",
        ),
        (E::Tls("handshake"), "Tls: the secure connection failed"),
        (E::BadUri("x".into()), "BadUri: the address can't be read"),
        (
            E::InvalidProxyUrl,
            "InvalidProxyUrl: the proxy address can't be read",
        ),
        (
            E::ConnectProxyFailed("no".into()),
            "ConnectProxyFailed: the proxy refused the connection",
        ),
        (
            E::TooManyRedirects,
            "Redirect: the redirects didn't lead to an answer",
        ),
        (E::BodyStalled, "Request: the request failed"),
    ]
}

#[test]
fn test_other_errors_give_their_type_and_text() {
    for (error, expected) in faults() {
        assert_eq!(one_line(&error), expected);
    }
    let invalid = ureq::http::HeaderValue::from_str("a\nb").unwrap_err();
    assert_eq!(
        one_line(&ureq::Error::Http(invalid.into())),
        "Http: the request can't be built"
    );
}

#[test]
fn test_safe_url_drops_the_query_and_fragment() {
    let url = "https://example.test/page";
    let cases = [
        (url.to_owned(), url.to_owned()),
        (format!("{url}?a=1"), format!("{url}?…")),
        (format!("{url}#top"), format!("{url}?…")),
        (format!("{url}?"), url.to_owned()),
        (
            "https://example.test/x?current_lat=1&current_lng=2#f".to_owned(),
            "https://example.test/x?…".to_owned(),
        ),
    ];
    for (given, shown) in cases {
        assert_eq!(safe_url(&given), shown);
    }
}

/// `https://u:pw@h/a?x` used to keep `u:pw@`, a credential, in log lines and error messages.
#[test]
fn regression_safe_url_drops_the_user_info() {
    assert_eq!(safe_url("https://u:pw@h.test/a?x"), "https://h.test/a?…");
    assert_eq!(
        safe_url("https://only@h.test:8080/a"),
        "https://h.test:8080/a"
    );
    assert_eq!(safe_url("https://:pw@h.test/a"), "https://h.test/a");
}

/// An address that can't be parsed broke the error report instead of showing as a placeholder.
#[test]
fn regression_safe_url_of_an_address_httpx_cannot_parse_is_a_placeholder() {
    for url in ["http://a\u{0}b", "::::", "https://example.test/a\u{0}b"] {
        assert_eq!(safe_url(url), UNREADABLE_URL, "{url:?}");
    }
}

proptest! {
    #[test]
    fn property_safe_url_never_shows_a_query_value(secret in "[a-z0-9]{1,20}") {
        let shown = safe_url(&format!("https://example.test/path?q={secret}&x={secret}"));
        prop_assert!(!shown.contains("q=") && !shown.contains("x="));
        prop_assert!(shown.starts_with("https://example.test/path"));
    }

    #[test]
    fn property_safe_url_never_shows_the_query_fragment_or_user_info(
        user in "[a-z0-9]{8,16}",
        password in "[a-z0-9]{8,16}",
        query in "[a-z0-9]{8,16}",
        fragment in "[a-z0-9]{8,16}",
    ) {
        let shown = safe_url(&format!("https://{user}:{password}@host.test/path?k={query}#{fragment}"));
        prop_assert_eq!(&shown, "https://host.test/path?…");
        prop_assert!(![user, password, query, fragment].iter().any(|secret| shown.contains(secret.as_str())));
    }

    #[test]
    fn property_safe_url_never_raises(text in "\\PC{0,60}|.{0,60}") {
        prop_assert!(!safe_url(&text).is_empty());
    }
}
