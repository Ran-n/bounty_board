/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:48:32.077475
+ Revised: 	2026/12/20 15:21:37.273218
*/

//! The search of the country picker: which countries what is typed finds (`phone_countries::search_phone_countries`),
//! asked country by country as the open list draws.

use bounty_board_events::phone_countries::{PHONE_COUNTRIES, PhoneCountry, search_phone_countries};
use std::cell::RefCell;
use std::collections::HashSet;

/// What the last search found: the list asks about each of the 243 countries on every frame, and searches once.
#[derive(Debug, Default)]
pub struct CountrySearch(RefCell<Option<(String, HashSet<&'static str>)>>);

impl CountrySearch {
    /// Whether `query` finds the country `code`.
    pub fn finds(&self, query: &str, code: &str) -> bool {
        let mut last = self.0.borrow_mut();
        let fresh = last.take().filter(|(searched, _)| searched == query);
        let (_, found) = last.insert(fresh.unwrap_or_else(|| {
            let found = search_phone_countries(query);
            let codes = found.into_iter().map(|country| country.code).collect();
            (query.to_owned(), codes)
        }));
        found.contains(code)
    }
}

/// Every country to pick from, by name.
pub fn countries() -> &'static [PhoneCountry] {
    &PHONE_COUNTRIES
}
