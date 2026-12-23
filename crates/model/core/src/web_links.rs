/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:03.045733
+ Revised: 	2026/12/20 02:48:22.437644
*/

//! What may be handed to a browser or to Windows as a link: web addresses only. Links come from scraped pages, so
//! an address starting with `-` (read by a browser as a flag) or with another scheme (`file:`, `ms-msdt:`…) must
//! never reach one.
//!
//! The address is split as Python's `urllib.parse.urlsplit` (3.12) splits it, refusals included, so the same
//! texts are links here as in the Python app.

use crate::text;
use std::net::IpAddr;
use unicode_normalization::UnicodeNormalization;

/// The schemes of a web address.
pub const WEB_SCHEMES: [&str; 2] = ["http", "https"];

/// True for an `http(s)` address with a host.
pub fn is_web_link(url: &str) -> bool {
    let Some((scheme, netloc)) = scheme_and_netloc(url) else {
        return false;
    };
    WEB_SCHEMES.contains(&scheme.as_str())
        && !netloc.is_empty()
        && url == text::strip(url)
        && !url.contains('\0')
}

/// The scheme (lower case) and network location `urlsplit` finds, or `None` where it raises `ValueError`.
fn scheme_and_netloc(url: &str) -> Option<(String, String)> {
    let url: String = url
        .trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\r' | '\n'))
        .collect();
    let (scheme, rest) = split_scheme(&url);
    let Some(after) = rest.strip_prefix("//") else {
        return Some((scheme, String::new()));
    };
    let netloc = &after[..after.find(['/', '?', '#']).unwrap_or(after.len())];
    let (open, close) = (netloc.contains('['), netloc.contains(']'));
    if open != close || (open && !bracketed_netloc_ok(netloc)) || !nfkc_netloc_ok(netloc) {
        return None;
    }
    Some((scheme, netloc.to_owned()))
}

fn split_scheme(url: &str) -> (String, &str) {
    let scheme_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.');
    match url.find(':') {
        Some(at)
            if at > 0
                && url.starts_with(|c: char| c.is_ascii_alphabetic())
                && url[..at].chars().all(scheme_char) =>
        {
            (url[..at].to_ascii_lowercase(), &url[at + 1..])
        }
        _ => (String::new(), url),
    }
}

/// `_check_bracketed_netloc`: nothing before the bracket, only a port after it, and a real IPv6 (or IPvFuture)
/// address inside.
fn bracketed_netloc_ok(netloc: &str) -> bool {
    let host_and_port = netloc.rsplit_once('@').map_or(netloc, |(_, host)| host);
    let hostname = match host_and_port.split_once('[') {
        Some((before, bracketed)) => {
            let (hostname, port) = bracketed.split_once(']').unwrap_or((bracketed, ""));
            if !before.is_empty() || !(port.is_empty() || port.starts_with(':')) {
                return false;
            }
            hostname
        }
        None => host_and_port
            .split_once(':')
            .map_or(host_and_port, |(h, _)| h),
    };
    bracketed_host_ok(hostname)
}

fn bracketed_host_ok(hostname: &str) -> bool {
    if let Some(future) = hostname.strip_prefix('v') {
        let (version, rest) = future.split_once('.').unwrap_or((future, ""));
        return !version.is_empty()
            && version.chars().all(|c| c.is_ascii_hexdigit())
            && !rest.is_empty()
            && !rest.contains('\n');
    }
    // Python's ipaddress takes an IPv6 zone ("fe80::1%eth0"): not empty, one `%` only.
    let address = match hostname.split_once('%') {
        Some((_, zone)) if zone.is_empty() || zone.contains('%') => return false,
        Some((address, _)) => address,
        None => hostname,
    };
    matches!(address.parse::<IpAddr>(), Ok(IpAddr::V6(_)))
}

/// `_checknetloc`: a host that NFKC normalization would turn into URL punctuation (`℀` → `a/c`) is refused.
fn nfkc_netloc_ok(netloc: &str) -> bool {
    if netloc.is_ascii() {
        return true;
    }
    let bare: String = netloc
        .chars()
        .filter(|c| !matches!(c, '@' | ':' | '#' | '?'))
        .collect();
    let normalized: String = bare.nfkc().collect();
    normalized == bare || !normalized.contains(['/', '?', '#', '@', ':'])
}

/// `scheme://host` of a link, for the logs; never the path or the query (map links carry venue addresses).
pub fn link_origin(url: &str) -> String {
    let Some((scheme, netloc)) = scheme_and_netloc(url) else {
        return "<unparsable link>".to_owned();
    };
    let or_unknown = |part: String| {
        if part.is_empty() {
            "?".to_owned()
        } else {
            part
        }
    };
    let host = host_of(&netloc).to_lowercase();
    format!("{}://{}", or_unknown(scheme), or_unknown(host))
}

/// The host of `netloc`, without who signs in, the port or an IPv6 address's brackets.
fn host_of(netloc: &str) -> &str {
    let host = netloc.rsplit_once('@').map_or(netloc, |(_, host)| host);
    match host.strip_prefix('[') {
        Some(bracketed) => bracketed.split(']').next().unwrap_or(bracketed),
        None => host.split(':').next().unwrap_or(host),
    }
}
