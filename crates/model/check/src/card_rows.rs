/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:46:01.437712
+ Revised: 	2026/12/20 14:46:01.437712
*/

//! How a tab of cards lays them out: titled groups, as many cards side by side as the window has room for.

use crate::recency::Recency;
use bounty_board_core::words::Words;
use bounty_board_products::products::category_label_in;
use jiff::Timestamp;

/// A row of the list: a group's title with how many cards it has, or cards side by side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardRow<G, T> {
    Title(G, usize),
    Cards(Vec<T>),
}

/// The titled `groups`, `columns` cards to a row. A group without cards has no title either.
pub fn card_rows<G, T>(groups: Vec<(G, Vec<T>)>, columns: usize) -> Vec<CardRow<G, T>> {
    let mut rows = Vec::new();
    for (title, cards) in groups {
        if cards.is_empty() {
            continue;
        }
        rows.push(CardRow::Title(title, cards.len()));
        let mut cards = cards.into_iter().peekable();
        while cards.peek().is_some() {
            rows.push(CardRow::Cards(
                cards.by_ref().take(columns.max(1)).collect(),
            ));
        }
    }
    rows
}

/// How many cards fit side by side in a window `width` wide: one, or what the last of `steps` (a width and its
/// count, the narrowest first) it reaches says.
pub fn columns_for(width: f32, steps: &[(f32, usize)]) -> usize {
    let reached = steps.iter().rev().find(|(from, _)| width >= *from);
    reached.map_or(1, |(_, columns)| *columns)
}

/// What a card says of its item in a badge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardBadge {
    /// Gone from the site since then.
    Removed(Timestamp),
    /// First seen then.
    New(Timestamp),
    /// Last changed then.
    Changed(Timestamp),
    /// So many days to go.
    Countdown(i64),
    /// A product's category, as the site calls it.
    Category(String),
    /// Anything else, as published.
    Other(String),
}

impl CardBadge {
    /// What it says, and its hint when it has one.
    pub fn words(&self, words: &Words<'_>) -> (String, Option<String>) {
        let tr = words.translator();
        let dated = |text: &str, hint: &str, when: Timestamp| {
            let when = words.local_stamp(when);
            (tr.t(text, &[]), Some(tr.t(hint, &[("when", &when)])))
        };
        match self {
            Self::Removed(when) => dated("badge.removed", "badge.gone_since", *when),
            Self::New(when) => dated("badge.new", "badge.first_seen", *when),
            Self::Changed(when) => dated("badge.changed", "badge.changed_at", *when),
            Self::Countdown(days) => (words.countdown(Some(*days)).unwrap_or_default(), None),
            Self::Category(category) => {
                let hint = tr.t("products.category", &[]);
                (category_label_in(tr, category), Some(hint))
            }
            Self::Other(text) => (text.clone(), None),
        }
    }
}

/// NEW and CHANGED, while `item` is either.
pub(crate) fn recent_badges(item: &impl Recency, now: Timestamp) -> Vec<CardBadge> {
    let new = item.is_new(now).then(|| CardBadge::New(item.first_seen()));
    let changed = item.last_changed_at().filter(|_| item.is_changed(now));
    new.into_iter()
        .chain(changed.map(CardBadge::Changed))
        .collect()
}
