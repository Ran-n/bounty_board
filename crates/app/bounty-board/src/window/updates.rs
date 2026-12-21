/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 22:20:45.897596
+ Revised: 	2026/12/20 22:20:45.897596
*/

//! The Settings tab and the buttons for a new version it shares with the header: what the notice offers, what a click
//! on it does, and when it is looked at again (a check for new versions ended, the download went on).

use crate::{composition::Services, logging};
use bounty_board_ui_settings::{FromModel, SettingsTab, UpdateActions};
use bounty_board_ui_workspace::{Acted, Offer, Progress, UpdateNotice};
use bounty_board_update::Action;
use gpui::{App, AppContext, Entity, Window};
use std::{rc::Rc, sync::Arc};

const TARGET: &str = "bounty_board::update";

/// The Settings tab, and the header's notice of a new version.
pub fn settings_tab(
    services: &Services,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<SettingsTab>, Rc<dyn UpdateNotice>) {
    let actions = cx.new(|cx| {
        let quit = Rc::new(|cx: &mut App| {
            cx.quit();
            true
        });
        let installs = services.installs.clone();
        UpdateActions::new(services.updates.clone(), installs, quit, cx)
    });
    follow(services, &actions, cx);
    let wired = wired(services);
    let tab = cx.new(|cx| SettingsTab::new(wired, actions.clone(), window, cx));
    let notice = Notice {
        actions,
        settings: tab.clone(),
    };
    (tab, Rc::new(notice))
}

fn wired(services: &Services) -> bounty_board_ui_settings::Services {
    let data = FromModel {
        board: services.board.clone(),
        stores: services.stores.clone(),
        geocoding: services.geocoding.clone(),
        notifications: services.notification_setup.clone(),
        diagnostics: services.diagnostics.clone(),
        scheduler: services.scheduler.clone(),
    };
    let log_level = match logging::asked() {
        logging::Asked::Level { python, .. } => Some(python),
        logging::Asked::Nothing | logging::Asked::Unknown(_) => None,
    };
    bounty_board_ui_settings::Services {
        data: Arc::new(data),
        settings: services.settings.clone(),
        browsers: services.browsers.clone(),
        start_at_logon: services.start_at_logon.clone(),
        licence: services.licence.clone(),
        clock: services.clock.clone(),
        opener: services.folders.clone(),
        folders: bounty_board_ui_settings::Folders {
            data: services.data_folder.clone(),
            logs: services.log_folder.clone(),
        },
        log_level,
    }
}

/// Say at start how the last update went; look again after each background check, which may have found a version; and
/// draw the header again whenever the buttons change.
fn follow(services: &Services, actions: &Entity<UpdateActions>, cx: &mut App) {
    actions.update(cx, |actions, cx| actions.announce_update(None, cx));
    cx.observe(actions, |_, cx| cx.refresh_windows()).detach();
    let (sender, checked) = async_channel::bounded(1);
    services.scheduler.subscribe(move || {
        if matches!(sender.try_send(()), Err(error) if error.is_closed()) {
            tracing::debug!(target: TARGET, "the window is gone; nobody looks at the new versions again");
        }
    });
    let actions = actions.downgrade();
    cx.spawn(async move |cx| {
        while checked.recv().await.is_ok() {
            if actions.update(cx, UpdateActions::look_again).is_err() {
                return; // the window is gone
            }
        }
    })
    .detach();
}

/// The header's notice: the Updates section's buttons, seen from the header.
struct Notice {
    actions: Entity<UpdateActions>,
    settings: Entity<SettingsTab>,
}

impl UpdateNotice for Notice {
    fn offer(&self, cx: &App) -> Option<Offer> {
        let notice = self.actions.read(cx).header()?;
        let progress = match notice.action {
            Some(Action::Wait) => Progress::UnderWay,
            Some(Action::Install | Action::Restart) | None => Progress::Waiting,
        };
        Some(Offer {
            label: notice.label.into(),
            progress,
        })
    }

    fn act(&self, cx: &mut App) -> Acted {
        let acted = self.actions.update(cx, UpdateActions::act_from_header);
        if acted { Acted::Yes } else { Acted::No }
    }

    fn reveal(&self, cx: &mut App) {
        self.settings.update(cx, SettingsTab::reveal_updates);
    }
}
