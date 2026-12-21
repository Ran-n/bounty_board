/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 22:20:45.866381
+ Revised: 	2026/12/21 05:08:37.663789
*/

//! The tabs of the window, each on the use cases it reads and changes.

use crate::composition::Services;
use bounty_board_ui_shared::tab::TabId;
use bounty_board_ui_workspace::{AnyTab, tab};
use gpui::{App, AppContext, Window};
use std::sync::Arc;

pub fn events(services: &Services, window: &mut Window, cx: &mut App) -> Box<dyn AnyTab> {
    let data = bounty_board_ui_events::FromModel {
        board: services.board.clone(),
    };
    let wired = bounty_board_ui_events::Services {
        data: Arc::new(data),
        settings: services.settings.clone(),
        browsers: services.browsers.clone(),
        clock: services.clock.clone(),
    };
    let view = cx.new(|cx| bounty_board_ui_events::EventsTab::new(wired, window, cx));
    tab(TabId::Events, view)
}

pub fn products(services: &Services, window: &mut Window, cx: &mut App) -> Box<dyn AnyTab> {
    let data = bounty_board_ui_products::FromModel {
        watch: services.products.clone(),
        pictures: services.product_pictures.clone(),
        scheduler: services.scheduler.clone(),
    };
    let wired = bounty_board_ui_products::Services {
        data: Arc::new(data),
        settings: services.settings.clone(),
        browsers: services.browsers.clone(),
        clock: services.clock.clone(),
    };
    let view = cx.new(|cx| bounty_board_ui_products::ProductsTab::new(wired, window, cx));
    tab(TabId::Products, view)
}

pub fn players(services: &Services, window: &mut Window, cx: &mut App) -> Box<dyn AnyTab> {
    let data = bounty_board_ui_players::FromModel {
        players: services.players.clone(),
        entries: services.entries.clone(),
        rules: services.auto_entry_rules.clone(),
        notifications: services.notification_setup.clone(),
    };
    let wired = bounty_board_ui_players::Services {
        data: Arc::new(data),
        settings: services.settings.clone(),
        clock: services.clock.clone(),
    };
    let view = cx.new(|cx| bounty_board_ui_players::PlayersTab::new(wired, window, cx));
    tab(TabId::Players, view)
}

pub fn tournaments(services: &Services, window: &mut Window, cx: &mut App) -> Box<dyn AnyTab> {
    let data = bounty_board_ui_tournaments::FromModel {
        board: services.board.clone(),
        players: services.players.clone(),
    };
    let wired = bounty_board_ui_tournaments::Services {
        data: Arc::new(data),
        panels: super::places::panels(services),
        settings: services.settings.clone(),
        clock: services.clock.clone(),
    };
    let view = cx.new(|cx| bounty_board_ui_tournaments::TournamentsTab::new(wired, window, cx));
    tab(TabId::Regionals, view)
}

pub fn alerts(services: &Services, window: &mut Window, cx: &mut App) -> Box<dyn AnyTab> {
    let data = bounty_board_ui_alerts::FromModel {
        board: services.board.clone(),
        players: services.players.clone(),
        setup: services.notification_setup.clone(),
    };
    let wired = bounty_board_ui_alerts::Services {
        data: Arc::new(data),
        settings: services.settings.clone(),
        browsers: services.browsers.clone(),
        clock: services.clock.clone(),
    };
    let view = cx.new(|cx| bounty_board_ui_alerts::AlertsTab::new(wired, window, cx));
    tab(TabId::Alerts, view)
}
