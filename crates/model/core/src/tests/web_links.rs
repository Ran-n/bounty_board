/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:02.694234
+ Revised: 	2026/12/20 14:36:28.247544
*/

//! Ported from `tests/domain/test_web_links.py`: what may be handed to a browser is a web address with a host,
//! and nothing else, whatever the text.

use crate::web_links::{WEB_SCHEMES, is_web_link};
use proptest::prelude::*;

#[test]
fn test_web_addresses_with_a_host_are_links() {
    for url in [
        "http://a.test/x",
        "https://a.test",
        "HTTPS://A.TEST/?q=1#f",
        "http://[::1]:80/",
    ] {
        assert!(is_web_link(url), "{url}");
    }
}

#[test]
fn test_anything_else_is_not_a_link() {
    for url in [
        "",
        "-flag",
        "file:///c:/x",
        "ms-msdt:/id",
        "https://",
        "/relative",
        " https://a.test",
        "https://a.test ",
        "https://a.test/\0",
    ] {
        assert!(!is_web_link(url), "{url:?}");
    }
}

#[test]
fn test_an_address_the_parser_rejects_is_not_a_link_and_does_not_raise() {
    for url in ["http://[::1", "https://[bad/x", "http://[::1]x:80/"] {
        assert!(!is_web_link(url), "{url}");
    }
}

proptest! {
    #[test]
    fn property_any_text_is_judged_without_raising_and_a_link_is_http_or_https(url in any::<String>()) {
        if is_web_link(&url) {
            let scheme = url.split(':').next().unwrap_or_default().to_lowercase();
            prop_assert!(WEB_SCHEMES.contains(&scheme.as_str()));
            prop_assert!(url == crate::text::strip(&url) && !url.contains('\0'));
        }
    }
}

#[test]
fn unit_brackets_hold_an_ipv6_address_or_a_future_one_only() {
    let links = [
        "http://user@[fe80::1%25eth0]:8080/",
        "http://[fe80::1%eth0]/",
        "http://[v1.fe]/",
        "http://a]b[c/",
        "http://[::1]/[",
    ];
    let expected = [true, true, true, false, true];
    for (url, link) in links.into_iter().zip(expected) {
        assert_eq!(is_web_link(url), link, "{url}");
    }
    for url in [
        "http://[1.2.3.4]/",
        "http://[fe80::1%]/",
        "http://[v1]/",
        "http://[vzz.x]/",
        "http://x[::1]/",
        "http://a.test]/",
        "http://[::1%a%b]/",
        "http://[x@a]b/",
    ] {
        assert!(!is_web_link(url), "{url}");
    }
}

#[test]
fn unit_a_host_that_normalizes_to_url_punctuation_is_refused() {
    assert!(!is_web_link("http://a\u{2100}b.test/"));
    assert!(is_web_link("http://caf\u{e9}.test/"));
    assert!(is_web_link("http://\u{ff41}.test/"));
}

#[test]
fn unit_tabs_and_newlines_inside_are_dropped_as_urlsplit_drops_them() {
    assert!(is_web_link("ht\ttps://a.test/"));
    assert!(!is_web_link("1http://a.test/"));
    assert!(!is_web_link("ht_tp://a.test/"));
}

#[test]
fn test_link_origin_keeps_scheme_and_host_only() {
    let cases = [
        (
            "https://www.google.com/maps/search/?q=Rua+X+12",
            "https://www.google.com",
        ),
        ("http://[bad", "<unparsable link>"),
        ("-flag", "?://?"),
        ("file:///c:/secret", "file://?"),
        (
            "https://ana:pw@Tienda.test:8443/x",
            "https://tienda.test",
        ),
        ("http://[::1]:80/x", "http://::1"),
    ];
    for (url, origin) in cases {
        assert_eq!(crate::web_links::link_origin(url), origin, "{url}");
    }
}
