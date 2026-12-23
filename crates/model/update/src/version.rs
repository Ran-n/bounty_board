/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:50.646219
+ Revised: 	2026/12/20 01:11:33.055670
*/

//! A release's version number, compared as numbers (`0.10.0` is newer than `0.9.0`): `v1.2.3` or `1.2.3` and
//! nothing before or after (no `-rc1`), as the Python app's `domain/updates.py` reads them.

use bounty_board_core::python::repr::quoted;
use bounty_board_core::text::strip;
use std::{cmp::Ordering, fmt};

/// One number of a version, of any size (Python's `int` has no upper bound, so neither has this): its decimal
/// digits without leading zeros (`0` for zero).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Part(Box<str>);

impl Part {
    /// The number written in `digits` (ASCII digits only, at least one); `None` for anything else.
    pub fn from_digits(digits: &str) -> Option<Self> {
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let bare = digits.trim_start_matches('0');
        Some(Self(if bare.is_empty() { "0" } else { bare }.into()))
    }
}

impl From<u64> for Part {
    fn from(number: u64) -> Self {
        Self(number.to_string().into())
    }
}

impl PartialEq<u64> for Part {
    fn eq(&self, other: &u64) -> bool {
        *self.0 == *other.to_string()
    }
}

impl Ord for Part {
    /// As numbers: with no leading zeros, more digits is a bigger number, and equal lengths compare digit by digit.
    fn cmp(&self, other: &Self) -> Ordering {
        self.0
            .len()
            .cmp(&other.0.len())
            .then_with(|| self.0.cmp(&other.0))
    }
}

impl PartialOrd for Part {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// `major.minor.patch`, ordered by its numbers.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: Part,
    pub minor: Part,
    pub patch: Part,
}

impl Version {
    pub fn new(major: u64, minor: u64, patch: u64) -> Self {
        Self {
            major: major.into(),
            minor: minor.into(),
            patch: patch.into(),
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Text that is not a version number; its message quotes the text as Python's `repr` does.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a version number: {}", quoted(.0))]
pub struct NotAVersion(pub String);

/// The version in `v1.2.3` or `1.2.3` (white space around it ignored); [`NotAVersion`] for anything else
/// (`unknown`, `1.2`, `v1.2.3-rc1`, `V1.2.3`, digits of other scripts).
pub fn parse_version(text: &str) -> Result<Version, NotAVersion> {
    let refused = || NotAVersion(text.to_owned());
    let trimmed = strip(text);
    let bare = trimmed.strip_prefix('v').unwrap_or(trimmed);
    let mut parts = bare.split('.');
    let mut number = || parts.next().and_then(Part::from_digits);
    let (Some(major), Some(minor), Some(patch)) = (number(), number(), number()) else {
        return Err(refused());
    };
    if parts.next().is_some() {
        return Err(refused());
    }
    Ok(Version {
        major,
        minor,
        patch,
    })
}

/// [`parse_version`], with `None` for text that isn't a version (an unknown running version, no skipped one).
pub fn version_or_none(text: &str) -> Option<Version> {
    parse_version(text).ok()
}
