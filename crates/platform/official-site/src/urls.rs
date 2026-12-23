/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:22.255059
+ Revised: 	2026/12/15 15:20:22.255059
*/

//! Links made absolute as Python's `urllib.parse.urljoin` makes them (3.12), so stored links stay byte for byte
//! the ones the Python app stored: no normalisation, percent-encoding or host lower-casing.

/// Schemes whose links are resolved against a base (Python's `uses_relative`).
const USES_RELATIVE: [&str; 20] = [
    "", "ftp", "http", "gopher", "nntp", "imap", "wais", "file", "https", "shttp", "mms",
    "prospero", "rtsp", "rtsps", "rtspu", "sftp", "svn", "svn+ssh", "ws", "wss",
];
/// Schemes with a network location (Python's `uses_netloc`).
const USES_NETLOC: [&str; 27] = [
    "",
    "ftp",
    "http",
    "gopher",
    "nntp",
    "telnet",
    "imap",
    "wais",
    "file",
    "mms",
    "https",
    "shttp",
    "snews",
    "prospero",
    "rtsp",
    "rtsps",
    "rtspu",
    "rsync",
    "svn",
    "svn+ssh",
    "sftp",
    "nfs",
    "git",
    "git+ssh",
    "ws",
    "wss",
    "itms-services",
];
/// Schemes whose path may carry `;params` (Python's `uses_params`).
const USES_PARAMS: [&str; 16] = [
    "", "ftp", "hdl", "prospero", "http", "imap", "https", "shttp", "rtsp", "rtsps", "rtspu",
    "sip", "sips", "mms", "sftp", "tel",
];

/// A URL's six parts, as `urlparse` gives them.
#[derive(Debug, Default)]
struct Parts {
    scheme: String,
    netloc: String,
    path: String,
    params: String,
    query: String,
    fragment: String,
}

/// `link` made absolute against `base`.
pub fn urljoin(base: &str, link: &str) -> String {
    if base.is_empty() {
        return link.to_owned();
    }
    if link.is_empty() {
        return base.to_owned();
    }
    let bparts = urlparse(base, "");
    let mut parts = urlparse(link, &bparts.scheme);
    if parts.scheme != bparts.scheme || !USES_RELATIVE.contains(&parts.scheme.as_str()) {
        return link.to_owned();
    }
    if USES_NETLOC.contains(&parts.scheme.as_str()) {
        if !parts.netloc.is_empty() {
            return urlunparse(&parts);
        }
        parts.netloc = bparts.netloc.clone();
    }
    if parts.path.is_empty() && parts.params.is_empty() {
        parts.path = bparts.path;
        parts.params = bparts.params;
        if parts.query.is_empty() {
            parts.query = bparts.query;
        }
        return urlunparse(&parts);
    }
    parts.path = resolved(&bparts.path, &parts.path);
    urlunparse(&parts)
}

/// The path of `path` read against the base's path: dot segments resolved, as `urljoin` does.
fn resolved(base_path: &str, path: &str) -> String {
    let mut base_parts: Vec<&str> = base_path.split('/').collect();
    if base_parts.last() != Some(&"") {
        base_parts.pop(); // the last item is not a directory, so is not taken into account
    }
    let segments: Vec<&str> = if path.starts_with('/') {
        path.split('/').collect()
    } else {
        let all: Vec<&str> = base_parts.into_iter().chain(path.split('/')).collect();
        // drop the empty segments that would make redundant slashes when joined again
        let last = all.len() - 1;
        all.iter()
            .enumerate()
            .filter(|(at, segment)| *at == 0 || *at == last || !segment.is_empty())
            .map(|(_, segment)| *segment)
            .collect()
    };
    let mut kept: Vec<&str> = Vec::new();
    for segment in &segments {
        match *segment {
            ".." => {
                kept.pop();
            }
            "." => {}
            other => kept.push(other),
        }
    }
    if matches!(segments.last(), Some(&"." | &"..")) {
        kept.push(""); // a last relative directory keeps its trailing slash
    }
    let joined = kept.join("/");
    if joined.is_empty() {
        "/".to_owned()
    } else {
        joined
    }
}

/// `urlparse(url, scheme)`: `urlsplit`, then the path's `;params`.
fn urlparse(url: &str, default_scheme: &str) -> Parts {
    let mut parts = urlsplit(url, default_scheme);
    if USES_PARAMS.contains(&parts.scheme.as_str()) && parts.path.contains(';') {
        let at = match parts.path.rfind('/') {
            Some(slash) => parts.path[slash..].find(';').map(|semi| slash + semi),
            None => parts.path.find(';'),
        };
        if let Some(at) = at {
            parts.params = parts.path[at + 1..].to_owned();
            parts.path.truncate(at);
        }
    }
    parts
}

fn is_c0_or_space(c: char) -> bool {
    c <= ' '
}

/// `urlsplit(url, scheme)`: leading controls and spaces dropped, tabs and line breaks removed, then the scheme,
/// network location, fragment and query cut off in that order.
fn urlsplit(url: &str, default_scheme: &str) -> Parts {
    let clean = |text: &str| text.replace(['\t', '\r', '\n'], "");
    let mut rest = clean(url.trim_start_matches(is_c0_or_space));
    let mut parts = Parts {
        scheme: clean(default_scheme.trim_matches(is_c0_or_space)),
        ..Parts::default()
    };
    if let Some(colon) = rest.find(':')
        && colon > 0
        && rest.starts_with(|c: char| c.is_ascii_alphabetic())
        && rest[..colon]
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    {
        parts.scheme = rest[..colon].to_ascii_lowercase();
        rest = rest[colon + 1..].to_owned();
    }
    if let Some(after) = rest.strip_prefix("//") {
        let end = after.find(['/', '?', '#']).unwrap_or(after.len());
        parts.netloc = after[..end].to_owned();
        rest = after[end..].to_owned();
    }
    if let Some((before, fragment)) = rest.split_once('#') {
        parts.fragment = fragment.to_owned();
        rest = before.to_owned();
    }
    if let Some((before, query)) = rest.split_once('?') {
        parts.query = query.to_owned();
        rest = before.to_owned();
    }
    parts.path = rest;
    parts
}

/// `urlunparse`: the parts written back as one URL.
fn urlunparse(parts: &Parts) -> String {
    let mut url = parts.path.clone();
    if !parts.params.is_empty() {
        url = format!("{url};{}", parts.params);
    }
    if !parts.netloc.is_empty() {
        if !url.is_empty() && !url.starts_with('/') {
            url.insert(0, '/');
        }
        url = format!("//{}{url}", parts.netloc);
    } else if url.starts_with("//")
        || (!parts.scheme.is_empty()
            && USES_NETLOC.contains(&parts.scheme.as_str())
            && (url.is_empty() || url.starts_with('/')))
    {
        url = format!("//{url}");
    }
    if !parts.scheme.is_empty() {
        url = format!("{}:{url}", parts.scheme);
    }
    if !parts.query.is_empty() {
        url = format!("{url}?{}", parts.query);
    }
    if !parts.fragment.is_empty() {
        url = format!("{url}#{}", parts.fragment);
    }
    url
}
