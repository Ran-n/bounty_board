/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:32.181038
+ Revised: 	2026/12/21 03:12:52.200944
*/

//! Store events that don't exist, as a search of TCG+ would have stored them by 2026-10-04, and the fakes the tab reads
//! them through: Dragon Cards (store 7) 1.3 km from home, Hobby Port (store 30) 22 km away and Coruña Duel Hall (store
//! 40) 127 km away, with the players ran and ana, whom a fake TCG+ knows as `token-1` and `token-2`.

mod cards;
mod events;
mod fake_stores;

pub use cards::{ANA, Cards, RAN};
pub use events::{around, dragon, far, hobby, mixed, over, stocked};
pub use fake_stores::{FakeStores, Stored};

use crate::Services;
use bounty_board_core::testing::{FakeClock, start};
use bounty_board_settings::{Settings, SettingsRepository, testing::FakeSettings};
use bounty_board_stores::testing::home;
use std::sync::Arc;

/// Everything behind the tab.
pub struct World {
    pub data: Arc<FakeStores>,
    pub settings: Arc<FakeSettings>,
    pub clock: FakeClock,
    pub cards: Cards,
}

impl World {
    /// Nothing stored, nobody signed in, no home.
    pub fn new() -> Self {
        Self::signed_in(&[])
    }

    /// As [`Self::new`], with `players` (of [`RAN`] and [`ANA`]) signed in to TCG+.
    pub fn signed_in(players: &[i64]) -> Self {
        let settings = Arc::new(FakeSettings::default());
        let clock = FakeClock::new(start());
        let cards = Cards::new(players, &settings, &clock);
        Self {
            data: Arc::new(FakeStores::new(&settings)),
            settings,
            clock,
            cards,
        }
    }

    pub fn services(&self) -> Services {
        Services {
            data: self.data.clone(),
            cards: self.cards.services.clone(),
        }
    }

    pub fn settings(&self, change: impl FnOnce(&mut Settings)) {
        let mut change = Some(change);
        let mut once = |settings: &mut Settings| {
            if let Some(change) = change.take() {
                change(settings);
            }
        };
        self.settings.update(&mut once).expect("settings that save");
    }

    pub fn at_home(self) -> Self {
        self.settings(|settings| settings.home = home());
        self
    }

    /// These are found by a search of the radius in Settings, and TCG+ knows them for entering.
    pub fn found(&self, stored: Vec<Stored>) {
        let radius = self.settings.current().store_search_radius_km();
        self.cards.list(
            stored.iter().map(|stored| stored.event.clone()).collect(),
            &self.clock,
        );
        self.data.found(radius, stored);
    }
}
