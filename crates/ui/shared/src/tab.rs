/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:14.002044
+ Revised: 	2026/12/22 16:02:36.250577
*/

//! What a tab is to the window, and what it may ask of it. A tab never reaches another one: it emits a [`Request`]
//! and the shell (`ui/workspace`) acts.

use bounty_board_settings::ViewState;
use gpui::{Context, EventEmitter, Keystroke, Render};

/// The tabs, in the rail's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TabId {
    Regionals,
    Stores,
    Events,
    Products,
    Map,
    Players,
    Alerts,
    Settings,
}

impl TabId {
    pub const ALL: [Self; 8] = [
        Self::Regionals,
        Self::Stores,
        Self::Events,
        Self::Products,
        Self::Map,
        Self::Players,
        Self::Alerts,
        Self::Settings,
    ];

    /// As saved in the settings (`view.tab`).
    pub fn key(self) -> &'static str {
        match self {
            Self::Regionals => "regionals",
            Self::Stores => "stores",
            Self::Events => "events",
            Self::Products => "products",
            Self::Map => "map",
            Self::Players => "players",
            Self::Alerts => "alerts",
            Self::Settings => "settings",
        }
    }

    /// The tab saved as `key`; `None` when there is no such tab (any more).
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tab| tab.key() == key)
    }
}

/// Whether a tab used a key, so nothing else does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    Yes,
    No,
}

pub trait Tab: Render + EventEmitter<Request> {
    /// It is shown, or its data may have changed: read again.
    fn refresh(&mut self, cx: &mut Context<Self>);

    /// Whether the shell refreshes it when data changes; Players and Settings say no, since a field in use is
    /// never replaced.
    fn refreshes_itself(&self) -> bool {
        true
    }

    /// Put the filters and open cards in `view`, when hiding or quitting.
    fn save_into(&self, view: &mut ViewState);

    fn on_key(&mut self, _key: &Keystroke, _cx: &mut Context<Self>) -> Taken {
        Taken::No
    }
}

/// What a tab asks of the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// A Map button: the Map tab, or Google Maps when the place has no coordinates.
    ShowOnMap(MapTarget),
    /// "Pick on map" in Settings.
    PickHomeOnMap,
    OpenUpdates,
    RefreshHeader,
    CheckNow,
    /// The licence was checked from the tab: the window follows what it says now, the licence screen if it no longer
    /// holds.
    FollowLicence,
}

/// What a Map button is about, and whether it has coordinates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapTarget {
    Tournament {
        id: i64,
        located: bool,
        address: String,
    },
    Store {
        id: i64,
        located: bool,
        address: String,
    },
}

#[cfg(test)]
mod tests {
    use super::TabId;

    #[test]
    fn unit_a_tab_goes_by_its_saved_key() {
        for tab in TabId::ALL {
            assert_eq!(TabId::from_key(tab.key()), Some(tab));
        }
        assert_eq!(TabId::from_key("gone"), None);
    }
}
