/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 22:20:45.779648
+ Revised: 	2026/12/20 22:20:45.779648
*/

//! The window on the app's use cases: the tabs built so far, the licence screen, and what the header's notice of a new
//! version does. A tab not built yet keeps the window's empty place ([`empty`]). The demo world and, in phase 4, the
//! real one are both wired here.

mod lock;
mod shell;
mod tabs;
mod updates;

use crate::composition::Services;
use bounty_board_ui_shared::{tab::TabId, theme::Brightness};
use bounty_board_ui_workspace::{MakeParts, Parts, Setup, Tray, empty, tab};
use gpui::{App, Window};
use std::rc::Rc;

/// The window, wired to `services`.
pub fn setup(services: &Services, tray: Tray, appearance: Option<Brightness>) -> Setup {
    let unlocked = shell::Unlocked::default();
    Setup {
        services: shell::frame(services, &unlocked),
        make_parts: make_parts(services.clone()),
        make_lock: lock::make_lock(services, unlocked),
        tray,
        appearance,
    }
}

/// What the window's own frame reads of the model.
pub fn frame(services: &Services) -> bounty_board_ui_workspace::Services {
    shell::frame(services, &shell::Unlocked::default())
}

fn make_parts(services: Services) -> MakeParts {
    Rc::new(move |window: &mut Window, cx: &mut App| {
        let (settings, updates) = updates::settings_tab(&services, window, cx);
        let tabs = TabId::ALL.map(|id| match id {
            TabId::Events => tabs::events(&services, window, cx),
            TabId::Products => tabs::products(&services, window, cx),
            TabId::Players => tabs::players(&services, window, cx),
            TabId::Settings => tab(id, settings.clone()),
            TabId::Regionals | TabId::Stores | TabId::Map | TabId::Alerts => empty::tab_of(id, cx),
        });
        Parts {
            tabs: tabs.into(),
            map: empty::map(),
            updates,
        }
    })
}
