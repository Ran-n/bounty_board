/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:25.695242
+ Revised: 	2026/12/22 15:38:04.287752
*/

//! What the details of a store event say, as JSON for the UI tests.

use super::details_parts::{changes_title, count_role};
use crate::history::history_lines;
use bounty_board_stores::{Badge, Fact, StoreEventDetails, page_words};
use serde_json::{Value, json};

pub(super) fn badges(badges: &[Badge]) -> Value {
    let told = |badge: &Badge| json!([badge.text, format!("{:?}", badge.tone), badge.hint]);
    badges.iter().map(told).collect()
}

fn facts(facts: &[Fact]) -> Value {
    facts
        .iter()
        .map(|fact| json!([fact.name, fact.value]))
        .collect()
}

pub(super) fn summary(page: &StoreEventDetails) -> Value {
    let shown = page_words().summary(page);
    let entrants = shown.entrants;
    json!({
        "count": entrants.count, "places": entrants.places, "filled": entrants.filled, "full": entrants.full,
        "count_colour": format!("{:?}", count_role(&entrants)),
        "standing": badges(&shown.badges), "facts": facts(&shown.facts), "read": page_words().read_at(page),
    })
}

pub(super) fn more(page: &StoreEventDetails) -> Value {
    let shown = page_words().more(page);
    let changes = (!shown.changes.is_empty())
        .then(|| json!({"title": changes_title(), "lines": history_lines(&shown.changes)}));
    json!({"facts": facts(&shown.facts), "texts": facts(&shown.texts), "changes": changes})
}
