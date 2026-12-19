/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:01.451820
+ Revised: 	2026/12/15 12:57:01.451820
*/

//! Store event types (Store Tournament, Pre-release, Heroines Battle, ...), read from a series title.
//!
//! A title none of [`STORE_EVENT_KINDS`] matches is its own type, named from the title without its dates and
//! tags; alerts and settings list those under "Other". When a type joins [`STORE_EVENT_KINDS`], saved settings
//! that alerted for "Other" keep alerting for it ([`upgrade_alert_kinds`]).

use crate::dates::compiled;
use crate::text;
use regex::Regex;
use std::sync::LazyLock;

/// Event types in display order, each with the words that give it away in a series title (first match wins).
pub const STORE_EVENT_KINDS: [(&str, &[&str]); 8] = [
    ("Store Tournament", &["store tournament", "standard battle"]),
    ("Store Championship", &["store championship"]),
    ("Pre-release", &["pre-release", "prerelease", "pre release"]),
    ("Release Event", &["release event", "launch event"]),
    ("Pirates Party", &["pirates party"]),
    ("Heroines Battle", &["heroines battle"]),
    ("Extra Grand Battle", &["extra grand battle"]),
    ("Treasure Cup", &["treasure cup"]),
];
/// Type of a series none of [`STORE_EVENT_KINDS`] matches and whose title names nothing once dates are gone.
///
/// In the alert settings it also stands for every type named from its own title.
pub const OTHER_KIND: &str = "Other";
/// Every store event type the alert settings list, in display order, "Other" last.
pub const ALL_STORE_EVENT_KINDS: [&str; 9] = [
    "Store Tournament",
    "Store Championship",
    "Pre-release",
    "Release Event",
    "Pirates Party",
    "Heroines Battle",
    "Extra Grand Battle",
    "Treasure Cup",
    OTHER_KIND,
];
/// The types settings saved by 0.18.0 and before knew; those files don't say which (`known_kinds` came later).
pub const KINDS_KNOWN_UNTIL_0_18: [&str; 8] = [
    "Store Tournament",
    "Store Championship",
    "Pre-release",
    "Release Event",
    "Pirates Party",
    "Extra Grand Battle",
    "Treasure Cup",
    OTHER_KIND,
];

const MONTH: &str = "january|february|march|april|may|june|july|august|september|october|november|december\
                     |jan|feb|mar|apr|jun|jul|aug|sept|sep|oct|nov|dec";
const TITLE_EDGES: &[char] = &[' ', '-', '–', ':', '|', '·', ',', '.'];

/// Dates and tags a series title carries besides its type: `[October 2026]`, `[Official Shop]`, `(Season 2)`,
/// `2026`, `Vol.3`, `October`, `Oct-Dec`, `September-October`, "One Piece Card Game", "OP", "for stores".
static TITLE_NOISE: LazyLock<Regex> = LazyLock::new(|| {
    compiled(&format!(
        r"(?i)\[[^\]]*\]|\([^)]*\)|\b(?:19|20)\d{{2}}\b|\bvol\.?\s*\d+\b|\b(?:{MONTH})\b(?:\s*[-–]\s*\b(?:{MONTH})\b)?|\bone piece card game\b|\bOP\b|\bfor stores?\b"
    ))
});

/// Event type of a series title, e.g. "Pirates Party 2026 Vol.3" → "Pirates Party".
///
/// A title none of [`STORE_EVENT_KINDS`] matches is its own type, named by the title without its dates and tags
/// ("Girls Cup 2026 Vol.1" → "Girls Cup"), so a new kind of event shows by name instead of as "Other".
pub fn store_event_kind(series: &str) -> String {
    let title = text::casefold(series);
    let known = STORE_EVENT_KINDS
        .into_iter()
        .find(|(_, words)| words.iter().any(|word| title.contains(word)));
    if let Some((kind, _)) = known {
        return kind.to_owned();
    }
    let cleaned = text::single_spaced(&TITLE_NOISE.replace_all(series, " "));
    let named = cleaned.trim_matches(TITLE_EDGES);
    if named.is_empty() {
        OTHER_KIND.to_owned()
    } else {
        named.to_owned()
    }
}

/// The type as the alert settings list it: a type named from its own title counts as "Other".
pub fn alert_kind(kind: &str) -> &str {
    if ALL_STORE_EVENT_KINDS.contains(&kind) {
        kind
    } else {
        OTHER_KIND
    }
}

/// Types present among the events' `kinds`: the known ones in display order, then the named ones A-Z (ignoring
/// case), "Other" last.
pub fn store_event_kinds<'a>(kinds: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let present: Vec<&str> = kinds.into_iter().collect();
    let mut out: Vec<String> = STORE_EVENT_KINDS
        .into_iter()
        .map(|(kind, _)| kind)
        .filter(|kind| present.contains(kind))
        .map(str::to_owned)
        .collect();
    let mut named: Vec<&str> = Vec::new();
    for kind in &present {
        if !ALL_STORE_EVENT_KINDS.contains(kind) && !named.contains(kind) {
            named.push(kind);
        }
    }
    named.sort_by_key(|kind| text::casefold(kind));
    out.extend(named.into_iter().map(str::to_owned));
    if present.contains(&OTHER_KIND) {
        out.push(OTHER_KIND.to_owned());
    }
    out
}

/// `alert_kinds` saved when the app knew only the types `known`: each type learnt since then alerted under
/// "Other" until now, so it is ticked exactly when "Other" is. Display order; unknown names kept at the end.
pub fn upgrade_alert_kinds<A: AsRef<str>, K: AsRef<str>>(
    alert_kinds: &[A],
    known: &[K],
) -> Vec<String> {
    let chosen: Vec<&str> = alert_kinds.iter().map(AsRef::as_ref).collect();
    let known: Vec<&str> = known.iter().map(AsRef::as_ref).collect();
    let learnt = |kind: &&str| chosen.contains(&OTHER_KIND) && !known.contains(kind);
    let mut out: Vec<String> = ALL_STORE_EVENT_KINDS
        .into_iter()
        .filter(|kind| chosen.contains(kind) || learnt(kind))
        .map(str::to_owned)
        .collect();
    out.extend(
        chosen
            .iter()
            .filter(|kind| !ALL_STORE_EVENT_KINDS.contains(kind))
            .map(|kind| (*kind).to_owned()),
    );
    out
}
