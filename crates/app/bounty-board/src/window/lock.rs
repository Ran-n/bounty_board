/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 22:20:45.808045
+ Revised: 	2026/12/22 16:53:59.398062
*/

//! The licence screen, shown instead of the tabs until the app is licensed, with the notice of a new version and the
//! part of Settings an unlicensed copy may use above it.

use super::{shell::Unlocked, updates};
use crate::composition::Services;
use bounty_board_ui_licence::{FromModel, LicenceScreen, Licensed};
use bounty_board_ui_shared::{links, tab::TabId};
use bounty_board_ui_workspace::{LockDoors, MakeLock, lock_with, tab};
use gpui::{App, AppContext, Window};
use std::{rc::Rc, sync::Arc};

/// The screen; an activation on it opens the tabs.
pub fn make_lock(
    services: &Services,
    unlocked: Unlocked,
    ending: updates::Ending,
    actions: updates::Actions,
) -> MakeLock {
    let data = Arc::new(FromModel {
        licence: services.licence.clone(),
        checks: services.licence_checks.clone(),
    });
    let services = services.clone();
    Rc::new(move |window: &mut Window, cx: &mut App| {
        let wired = bounty_board_ui_licence::Services { data: data.clone() };
        let screen = cx.new(|cx| LicenceScreen::new(wired, window, cx));
        let browsers = services.browsers.clone();
        screen.update(cx, |screen, _| {
            screen.set_link_opener(Rc::new(move |url: &str, cx: &mut App| {
                links::open(&browsers, url, cx)
            }));
        });
        let unlocked = unlocked.clone();
        cx.subscribe(&screen, move |_, _: &Licensed, _| unlocked.tell())
            .detach();
        let made = actions.made(&services, &ending, cx);
        let (settings, notice) = updates::licence_settings(&services, made, window, cx);
        lock_with(
            screen,
            LockDoors {
                notice,
                settings: tab(TabId::Settings, settings),
            },
        )
    })
}
