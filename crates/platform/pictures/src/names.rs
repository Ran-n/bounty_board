/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:22.738807
+ Revised: 	2026/12/22 20:18:04.542787
*/

//! The file a picture is kept in: the BLAKE3 hash of its address plus the address's extension, lowercased, when
//! it is a short plain one, else `.img`. The address is read as Python's `urlsplit` and `PurePosixPath` read it,
//! so a copy the Python app saved has the same name.

/// The generic extension of an address without a usable one.
const GENERIC: &str = ".img";

/// `<blake3 of url>.<extension>`.
pub fn file_name(url: &str) -> String {
    let suffix = suffix(url_path(url)).to_lowercase();
    let usable = suffix.len() >= 2
        && suffix.len() <= 6
        && suffix.starts_with('.')
        && suffix[1..]
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
    let hash = blake3::hash(url.as_bytes()).to_hex();
    format!("{hash}{}", if usable { &suffix } else { GENERIC })
}

/// Whether `name` is a temp file a picture's copy is written through: `<file_name>.<random>.part`, the random
/// part letters, digits and `_` (Python's `NamedTemporaryFile` draws from `a-z0-9_`).
pub fn is_partial_name(name: &str) -> bool {
    name.strip_suffix(".part")
        .and_then(|rest| rest.rsplit_once('.'))
        .is_some_and(|(copy, random)| {
            is_file_name(copy)
                && !random.is_empty()
                && random
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        })
}

/// Whether `name` is one [`file_name`] gives: 64 lowercase hex digits, a dot, and a short plain extension.
pub fn is_file_name(name: &str) -> bool {
    let Some((hash, extension)) = name.split_once('.') else {
        return false;
    };
    let hex = hash.len() == 64
        && hash
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    let plain = (1..=5).contains(&extension.len())
        && extension
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
    hex && plain
}

/// The path of `url`, as Python 3.12's `urllib.parse.urlsplit` splits it off.
fn url_path(url: &str) -> String {
    let url: String = url
        .trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\r' | '\n'))
        .collect();
    let mut rest = without_scheme(&url);
    if let Some(after) = rest.strip_prefix("//") {
        rest = after.find(['/', '?', '#']).map_or("", |at| &after[at..]);
    }
    let rest = rest.split_once('#').map_or(rest, |(path, _)| path);
    rest.split_once('?')
        .map_or(rest, |(path, _)| path)
        .to_owned()
}

/// `url` past its scheme, when it starts with one (a letter, then letters, digits, `+`, `-` or `.`, then `:`).
fn without_scheme(url: &str) -> &str {
    let Some(colon) = url.find(':') else {
        return url;
    };
    let scheme = &url[..colon];
    let starts_with_letter = scheme
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic());
    let valid = scheme
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if starts_with_letter && valid {
        &url[colon + 1..]
    } else {
        url
    }
}

/// `PurePosixPath(path).suffix` (Python 3.12): the last component's text from its last dot, when that dot is
/// neither the first nor the last character.
fn suffix(path: String) -> String {
    let name = path
        .split('/')
        .rfind(|part| !part.is_empty() && *part != ".")
        .unwrap_or_default();
    match name.rfind('.') {
        Some(dot) if dot > 0 && dot < name.len() - 1 => name[dot..].to_owned(),
        _ => String::new(),
    }
}
