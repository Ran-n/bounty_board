/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 01:05:20.383846
+ Revised: 	2026/12/16 01:05:20.383846
*/

//! A picture address as the log shows it, split as Python's `urllib.parse.urlsplit` (3.12) split it: the host and
//! port as written, the scheme lowercased, any string accepted but the few `urlsplit` refused (a bracket left
//! open or closed alone, a bracketed host that isn't an IPv6 or IPvFuture address, a host that NFKC turns into a
//! separator).

use std::net::Ipv6Addr;
use unicode_normalization::UnicodeNormalization;

use super::BAD_ADDRESS;

/// The parts of an address the log line keeps.
struct Split<'a> {
    scheme: String,
    netloc: &'a str,
    path: &'a str,
}

/// `url` without its query string, fragment and user info, for the log (the message shown to the user carries no
/// address at all); an address `urlsplit` refused is shown as [`BAD_ADDRESS`].
pub fn plain(url: &str) -> String {
    let cleaned = clean(url);
    match split(&cleaned) {
        Some(parts) => {
            let host = parts
                .netloc
                .rsplit_once('@')
                .map_or(parts.netloc, |(_, host)| host);
            format!("{}://{host}{}", parts.scheme, parts.path)
        }
        None => BAD_ADDRESS.to_owned(),
    }
}

/// The address without its leading C0 controls and spaces, and without any tab or line break.
fn clean(url: &str) -> String {
    url.trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\r' | '\n'))
        .collect()
}

/// `urlsplit`'s scheme, network location and path; `None` where it raised.
fn split(url: &str) -> Option<Split<'_>> {
    let (scheme, rest) = scheme(url);
    let (netloc, rest) = match rest.strip_prefix("//") {
        Some(after) => {
            let end = after.find(['/', '?', '#']).unwrap_or(after.len());
            (&after[..end], &after[end..])
        }
        None => ("", rest),
    };
    if netloc.contains('[') != netloc.contains(']') {
        return None;
    }
    if netloc.contains('[') && !bracketed_netloc_is_valid(netloc) {
        return None;
    }
    let path = rest.split(['#', '?']).next().unwrap_or_default();
    netloc_survives_nfkc(netloc).then_some(Split {
        scheme,
        netloc,
        path,
    })
}

/// The lowercased scheme and the rest, when the text before the first colon is one (an ASCII letter, then
/// letters, digits, `+`, `-` and `.`); otherwise no scheme and the whole address.
fn scheme(url: &str) -> (String, &str) {
    let Some((head, rest)) = url.split_once(':') else {
        return (String::new(), url);
    };
    let starts_with_letter = head.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
    let all_scheme_chars = head
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if starts_with_letter && all_scheme_chars {
        (head.to_ascii_lowercase(), rest)
    } else {
        (String::new(), url)
    }
}

/// `_check_bracketed_netloc`: the host after the last `@` is a bracketed address with nothing before the bracket
/// and only a port after it.
fn bracketed_netloc_is_valid(netloc: &str) -> bool {
    let host_and_port = netloc.rsplit_once('@').map_or(netloc, |(_, host)| host);
    let host = match host_and_port.split_once('[') {
        Some((before, _)) if !before.is_empty() => return false,
        Some((_, bracketed)) => {
            let (host, port) = bracketed.split_once(']').unwrap_or((bracketed, ""));
            if !port.is_empty() && !port.starts_with(':') {
                return false;
            }
            host
        }
        None => host_and_port
            .split_once(':')
            .map_or(host_and_port, |(host, _)| host),
    };
    bracketed_host_is_valid(host)
}

/// `_check_bracketed_host`: an IPvFuture address (`v<hex>.<anything>`) or an IPv6 one, scope included.
fn bracketed_host_is_valid(host: &str) -> bool {
    if let Some(future) = host.strip_prefix('v') {
        let Some((version, rest)) = future.split_once('.') else {
            return false;
        };
        return !version.is_empty()
            && version.chars().all(|c| c.is_ascii_hexdigit())
            && !rest.is_empty();
    }
    let address = match host.split_once('%') {
        Some((address, scope)) if !scope.is_empty() && !scope.contains('%') => address,
        Some(_) => return false,
        None => host,
    };
    address.parse::<Ipv6Addr>().is_ok()
}

/// `_checknetloc`: a host beyond ASCII that NFKC normalisation changes must not gain a `/`, `?`, `#`, `@` or `:`.
fn netloc_survives_nfkc(netloc: &str) -> bool {
    if netloc.is_ascii() {
        return true;
    }
    let bare: String = netloc
        .chars()
        .filter(|c| !matches!(c, '@' | ':' | '#' | '?'))
        .collect();
    let normalised: String = bare.nfkc().collect();
    normalised == bare || !normalised.contains(['/', '?', '#', '@', ':'])
}
