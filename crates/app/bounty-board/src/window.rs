/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 22:20:45.779648
+ Revised: 	2026/12/22 16:53:59.360678
*/

//! The window on the app's use cases: every tab, the licence screen, the door to the Map tab and what the header's
//! notice of a new version does. The demo world and, in phase 4, the real one are both wired here.

mod lock;
mod places;
mod shell;
mod tabs;
mod updates;

use crate::composition::Services;
use bounty_board_ui_shared::{tab::TabId, theme::Brightness};
use bounty_board_ui_workspace::{MakeParts, Parts, Runner, Setup, Tray, tab};
use gpui::{App, Window};
use std::rc::Rc;

/// What the window is opened with, beside the use cases.
pub struct Wiring {
    pub tray: Tray,
    /// The look a test asks for.
    pub appearance: Option<Brightness>,
    pub runner: Runner,
    /// Where a quit is asked for, as the tray's Quit asks: the restart to update quits that way.
    pub quit: async_channel::Sender<&'static str>,
    /// The version an update replaced, when this start finishes one.
    pub updated_from: Option<String>,
}

/// The window, wired to `services`.
pub fn setup(services: &Services, wiring: Wiring) -> Setup {
    let unlocked = shell::Unlocked::default();
    let Wiring {
        tray,
        appearance,
        runner,
        quit,
        updated_from,
    } = wiring;
    let ending = updates::Ending { quit, updated_from };
    let actions = updates::Actions::default();
    Setup {
        services: shell::frame(services, &unlocked),
        on_open: updates::on_open(services, ending.clone(), actions.clone()),
        make_parts: make_parts(services.clone(), ending.clone(), actions.clone()),
        make_lock: lock::make_lock(services, unlocked, ending, actions),
        tray,
        appearance,
        runner,
    }
}

/// What the window's own frame reads of the model.
pub fn frame(services: &Services) -> bounty_board_ui_workspace::Services {
    shell::frame(services, &shell::Unlocked::default())
}

fn make_parts(services: Services, ending: updates::Ending, actions: updates::Actions) -> MakeParts {
    Rc::new(move |window: &mut Window, cx: &mut App| {
        let actions = actions.made(&services, &ending, cx);
        let (settings, updates) = updates::settings_tab(&services, actions, window, cx);
        let cards = places::store_cards(&services);
        let map = places::map(&services, &cards, window, cx);
        let tabs = TabId::ALL.map(|id| match id {
            TabId::Regionals => tabs::tournaments(&services, window, cx),
            TabId::Stores => places::stores(&services, &cards, window, cx),
            TabId::Events => tabs::events(&services, window, cx),
            TabId::Products => tabs::products(&services, window, cx),
            TabId::Map => tab(id, map.clone()),
            TabId::Players => tabs::players(&services, window, cx),
            TabId::Alerts => tabs::alerts(&services, window, cx),
            TabId::Settings => tab(id, settings.clone()),
        });
        Parts {
            tabs: tabs.into(),
            map: places::door(map),
            updates,
        }
    })
}
