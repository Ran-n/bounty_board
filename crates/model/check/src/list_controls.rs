/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:56:40.283753
+ Revised: 	2026/12/23 15:00:13.699690
*/

//! The choices the list tabs share: which of its two orders a list is in, and the filter by player (the Python
//! app's `ui/views/list_controls.py` and `player_filter.py`).

use bounty_board_players::Player;
use bounty_board_settings::view_state::GOING_ANYONE;
use std::collections::BTreeSet;

/// The order a list is in, of the two it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListOrder {
    orders: [&'static str; 2],
    current: usize,
}

impl ListOrder {
    /// The order `saved` names, or the first when it isn't one of `orders`.
    pub fn new(orders: [&'static str; 2], saved: &str) -> Self {
        Self {
            orders,
            current: usize::from(orders[1] == saved),
        }
    }

    /// The order in force, as saved.
    pub fn current(self) -> &'static str {
        self.orders[self.current]
    }

    /// The one a click goes to.
    pub fn other(self) -> &'static str {
        self.orders[1 - self.current]
    }

    pub fn switch(&mut self) {
        self.current = 1 - self.current;
    }
}

/// Filtering a tab by player: everything, anyone, or one player. Shared by the Tournaments tab (who's going) and
/// the Stores tab (registered on TCG+).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayerFilter {
    /// As saved: empty, [`GOING_ANYONE`] or a player's ID.
    value: String,
    /// The players offered: their ID and what they go by.
    players: Vec<(i64, String)>,
}

/// Whether the saved pick was of a player who is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Kept,
    FellBack,
}

impl PlayerFilter {
    pub fn new(saved: &str) -> Self {
        Self {
            value: saved.to_owned(),
            players: Vec::new(),
        }
    }

    /// The pick as saved.
    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn pick(&mut self, value: &str) {
        value.clone_into(&mut self.value);
    }

    /// Offer these players, in this order. A pick that isn't offered any more falls back to everything.
    pub fn set_players<'a>(&mut self, players: impl IntoIterator<Item = &'a Player>) -> Pick {
        let players = players.into_iter();
        self.players = players
            .filter_map(|player| Some((player.id?, player.handle())))
            .collect();
        let offered = self
            .options("", "")
            .iter()
            .any(|(key, _)| *key == self.value);
        if offered {
            return Pick::Kept;
        }
        self.value.clear();
        Pick::FellBack
    }

    /// Every pick and how it is called: everything, anyone, then each player.
    pub fn options(&self, all: &str, anyone: &str) -> Vec<(String, String)> {
        let fixed = [("", all), (GOING_ANYONE, anyone)];
        let fixed = fixed.map(|(key, text)| (key.to_owned(), text.to_owned()));
        let players = self
            .players
            .iter()
            .map(|(id, name)| (id.to_string(), name.clone()));
        fixed.into_iter().chain(players).collect()
    }

    /// With nobody to pick, the filter is greyed out and says why.
    pub fn has_players(&self) -> bool {
        !self.players.is_empty()
    }

    /// The players the filter keeps items for; `None` when it is off, and while there is nobody to pick: greyed out, a
    /// saved pick would hide everything with no way to clear it.
    pub fn picked(&self) -> Option<BTreeSet<i64>> {
        if !self.has_players() {
            return None;
        }
        if self.value == GOING_ANYONE {
            return Some(self.players.iter().map(|(id, _)| *id).collect());
        }
        self.value.parse().ok().map(|id| BTreeSet::from([id]))
    }
}
