/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:07.818572
+ Revised: 	2026/12/15 16:19:27.708787
*/

//! The queries tried for a venue, longest first: the whole string, then the same with the room dropped from the
//! venue name ("X Convention Centre - Ballroom ABCD", "X Center Exhibit Hall D" → "X Convention Centre", "X
//! Center"), then the last three parts, then the last two ("City, Country"); each once, none empty.

use bounty_board_core::text::strip;
use regex::Regex;
use std::sync::LazyLock;

/// A room named after the venue: " - …", or a hall, ballroom, room, suite or salon (an exhibit or exhibition
/// hall too) and whatever follows it.
static ROOM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\s+-\s+.*$|\s+(?:exhibit(?:ion)?\s+)?(?:hall|ballroom|room|suite|salon)\b.*$")
        .expect("the room pattern is a valid regex")
});

/// What to ask Nominatim for `venue`, in order.
pub fn candidate_queries(venue: &str) -> Vec<String> {
    let parts: Vec<&str> = venue
        .split(',')
        .filter(|part| !strip(part).is_empty())
        .map(|part| strip(part).trim_end_matches('.'))
        .collect();
    let without_room = match parts.split_first() {
        Some((first, rest)) => {
            let mut named = vec![without_room(first)];
            named.extend(rest.iter().map(|part| (*part).to_owned()));
            named.join(", ")
        }
        None => String::new(),
    };
    let last = |count: usize| parts[parts.len().saturating_sub(count)..].join(", ");
    let candidates = [parts.join(", "), without_room, last(3), last(2)];
    let mut queries: Vec<String> = Vec::new();
    for candidate in candidates {
        if !candidate.is_empty() && !queries.contains(&candidate) {
            queries.push(candidate);
        }
    }
    queries
}

fn without_room(name: &str) -> String {
    strip(&ROOM.replace_all(name, "")).to_owned()
}
