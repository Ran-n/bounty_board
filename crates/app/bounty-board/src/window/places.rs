/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 04:58:16.208600
+ Revised: 	2026/12/21 06:16:08.916710
*/

//! The tabs that show places: Stores and Map, which share one set of store event cards (one gate for the TCG+ pages
//! read at once), and the door the window knocks on to have the map look at a place or pick the home.

use crate::composition::Services;
use bounty_board_ui_map::MapTab;
use bounty_board_ui_shared::{
    background::Gate,
    store_event::{self, MAX_READING},
    tab::{MapTarget, TabId},
    tournament::PanelServices,
};
use bounty_board_ui_stores::StoresTab;
use bounty_board_ui_workspace::{AnyTab, MapDoor, tab};
use gpui::{App, AppContext, Entity, Window};
use std::{rc::Rc, sync::Arc};

/// What the store events' cards need, one set for the whole window.
pub fn store_cards(services: &Services) -> store_event::Services {
    let entries = store_event::FromModel {
        entries: services.entries.clone(),
        auto_entries: services.auto_entries.clone(),
        rules: services.auto_entry_rules.clone(),
    };
    store_event::Services {
        entries: Arc::new(entries),
        pages: services.store_pages.clone(),
        settings: services.settings.clone(),
        browsers: services.browsers.clone(),
        clock: services.clock.clone(),
        reading: Gate::new(MAX_READING),
    }
}

/// What a tournament's panels need: who is going, the prize pictures' saved copies (looked up on disk, so only by the
/// tabs' reads, on their workers), the browser.
pub fn panels(services: &Services) -> PanelServices {
    let pictures = services.pictures.clone();
    PanelServices {
        going: services.players.clone(),
        image: Arc::new(move |url: &str| pictures.image(url)),
        browsers: services.browsers.clone(),
    }
}

pub fn stores(
    services: &Services,
    cards: &store_event::Services,
    window: &mut Window,
    cx: &mut App,
) -> Box<dyn AnyTab> {
    let data = bounty_board_ui_stores::FromModel {
        board: services.board.clone(),
        stores: services.stores.clone(),
        scheduler: services.scheduler.clone(),
    };
    let wired = bounty_board_ui_stores::Services {
        data: Arc::new(data),
        cards: cards.clone(),
    };
    let view = cx.new(|cx| StoresTab::new(wired, window, cx));
    tab(TabId::Stores, view)
}

pub fn map(
    services: &Services,
    cards: &store_event::Services,
    window: &mut Window,
    cx: &mut App,
) -> Entity<MapTab> {
    let data = bounty_board_ui_map::FromModel {
        board: services.board.clone(),
        players: services.players.clone(),
        places: services.geocoding.clone(),
        scheduler: services.scheduler.clone(),
        stores: services.stores.clone(),
    };
    let wired = bounty_board_ui_map::Services {
        data: Arc::new(data),
        settings: services.settings.clone(),
        browsers: services.browsers.clone(),
        clock: services.clock.clone(),
        tiles: services.tiles.clone(),
        panels: panels(services),
        store_events: cards.clone(),
    };
    cx.new(|cx| MapTab::new(wired, window, cx))
}

/// The door to `map`.
pub fn door(map: Entity<MapTab>) -> Rc<dyn MapDoor> {
    Rc::new(Door(map))
}

/// What the window asks of the Map tab before it opens it.
struct Door(Entity<MapTab>);

impl MapDoor for Door {
    fn focus(&self, target: &MapTarget, cx: &mut App) {
        self.0.update(cx, |map, cx| map.focus(target, cx));
    }

    fn pick_home(&self, cx: &mut App) {
        self.0.update(cx, MapTab::pick_home);
    }
}
