/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:48:32.140708
+ Revised: 	2026/12/20 15:21:38.000449
*/

//! Where a player's automatic entry rule looks, as its dropdown lists it (Python's `_places`, `_place_key` and
//! `_with_place`). The rule itself is `model/entries`', which is built on this crate, so the window turns one into the
//! other.

use bounty_board_core::text::casefold;
use bounty_board_i18n::Translator;
use std::collections::BTreeMap;

const FAVOURITES: &str = "favourites";
const RADIUS: &str = "radius";
/// Before a store's TCG+ organizer ID.
const STORE: &str = "store:";

/// One place to pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RulePlace {
    /// The favourite stores.
    Favourites,
    /// Within the alert radius.
    Radius,
    /// One store, by its TCG+ organizer ID.
    Store(i64),
}

impl RulePlace {
    /// What the dropdown knows it by.
    pub fn key(self) -> String {
        match self {
            Self::Favourites => FAVOURITES.to_owned(),
            Self::Radius => RADIUS.to_owned(),
            Self::Store(id) => format!("{STORE}{id}"),
        }
    }

    /// The place called `key`; `None` when there is no such place.
    pub fn parse(key: &str) -> Option<Self> {
        match key {
            FAVOURITES => Some(Self::Favourites),
            RADIUS => Some(Self::Radius),
            _ => key.strip_prefix(STORE)?.parse().ok().map(Self::Store),
        }
    }
}

/// The places to pick, each with its words: the favourite stores and the alert radius first, then every store the app
/// knows, A-Z.
pub fn rule_places(stores: &BTreeMap<i64, String>, radius_km: i64) -> Vec<(RulePlace, String)> {
    rule_places_in(bounty_board_i18n::shared(), stores, radius_km)
}

/// [`rule_places`] in `translator`'s language.
pub fn rule_places_in(
    translator: &Translator,
    stores: &BTreeMap<i64, String>,
    radius_km: i64,
) -> Vec<(RulePlace, String)> {
    let favourites = translator.t("player.auto_favourites", &[]);
    let radius = translator.t("player.auto_radius", &[("km", &radius_km)]);
    let mut named: Vec<(&i64, &String)> = stores.iter().collect();
    named.sort_by_key(|(_, name)| casefold(name));
    let named = named
        .into_iter()
        .map(|(id, name)| (RulePlace::Store(*id), name.clone()));
    let first = [
        (RulePlace::Favourites, favourites),
        (RulePlace::Radius, radius),
    ];
    first.into_iter().chain(named).collect()
}
