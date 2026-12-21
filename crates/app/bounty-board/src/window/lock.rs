/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 22:20:45.808045
+ Revised: 	2026/12/20 22:20:45.808045
*/

//! The licence screen, shown instead of the tabs until the app is licensed.

use super::shell::Unlocked;
use crate::composition::Services;
use bounty_board_ui_licence::{FromModel, LicenceScreen, Licensed};
use bounty_board_ui_workspace::{MakeLock, lock};
use gpui::{App, AppContext, Window};
use std::{rc::Rc, sync::Arc};

/// The screen; an activation on it opens the tabs.
pub fn make_lock(services: &Services, unlocked: Unlocked) -> MakeLock {
    let data = Arc::new(FromModel {
        licence: services.licence.clone(),
        checks: services.licence_checks.clone(),
    });
    Rc::new(move |window: &mut Window, cx: &mut App| {
        let wired = bounty_board_ui_licence::Services { data: data.clone() };
        let screen = cx.new(|cx| LicenceScreen::new(wired, window, cx));
        let unlocked = unlocked.clone();
        cx.subscribe(&screen, move |_, _: &Licensed, _| unlocked.tell())
            .detach();
        lock(screen)
    })
}
