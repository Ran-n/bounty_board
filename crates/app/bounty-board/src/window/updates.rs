/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 22:20:45.897596
+ Revised: 	2026/12/27 12:16:07.246523
*/

//! The Settings tab and the buttons for a new version it shares with the header: what the notice offers, what a click
//! on it does, and when it is looked at again (a check for new versions ended, the download went on).

use crate::{composition::Services, logging};
use bounty_board_ui_settings::{FromModel, SettingsTab, UpdateActions};
use bounty_board_ui_workspace::{Acted, Offer, OnOpen, Progress, UpdateNotice};
use bounty_board_update::Action;
use gpui::{App, AppContext, Entity, Window};
use std::{cell::OnceCell, rc::Rc, sync::Arc};

const TARGET: &str = "bounty_board::update";
/// Why the app quits for an update, as the log says it.
const RESTARTING: &str = "restarting to update";

/// How a run ends and begins for an update: the quit it asks for, and the version a start after one replaced.
#[derive(Clone)]
pub struct Ending {
    pub quit: async_channel::Sender<&'static str>,
    pub updated_from: Option<String>,
}

/// The buttons for a new version, made once, as the window opens, and kept with it: the Settings tab and the header's
/// notice made later, once the app is licensed, use them.
#[derive(Clone, Default)]
pub struct Actions(Rc<OnceCell<Entity<UpdateActions>>>);

impl Actions {
    /// The buttons, made the first time they are asked for.
    pub fn made(
        &self,
        services: &Services,
        ending: &Ending,
        cx: &mut App,
    ) -> Entity<UpdateActions> {
        self.0.get_or_init(|| make(services, ending, cx)).clone()
    }
}

/// As the window opens, licensed or not, as Python's `announce_update` in `ui/app.py`: the first start after an update
/// says "Updated to", one after a failed update says why, and what earlier updates left is deleted.
pub fn on_open(services: &Services, ending: Ending, actions: Actions) -> OnOpen {
    let services = services.clone();
    Rc::new(move |_: &mut Window, cx: &mut App| {
        actions.made(&services, &ending, cx);
    })
}

fn make(services: &Services, ending: &Ending, cx: &mut App) -> Entity<UpdateActions> {
    let actions = cx.new(|cx| {
        let asked = ending.quit.clone();
        // The tray's way: the window hears it on its own loop, saves what it remembers and runs the shutdown steps.
        let quit = Rc::new(move |_: &mut App| asked.try_send(RESTARTING).is_ok());
        let installs = services.installs.clone();
        UpdateActions::new(services.updates.clone(), installs, quit, cx)
    });
    actions.update(cx, |actions, cx| {
        actions.announce_update(ending.updated_from.as_deref(), cx);
    });
    follow(services, &actions, cx);
    actions
}

/// The Settings tab, and the header's notice of a new version.
pub fn settings_tab(
    services: &Services,
    actions: Entity<UpdateActions>,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<SettingsTab>, Rc<dyn UpdateNotice>) {
    let wired = wired(services);
    let tab = cx.new(|cx| SettingsTab::new(wired, actions.clone(), window, cx));
    let notice = Notice {
        actions,
        settings: tab.clone(),
    };
    (tab, Rc::new(notice))
}

/// The part of the Settings tab the licence screen opens (Licence, Appearance, System, Updates, About), and the notice
/// of a new version shown above that screen: an unlicensed copy can still be updated.
pub fn licence_settings(
    services: &Services,
    actions: Entity<UpdateActions>,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<SettingsTab>, Rc<dyn UpdateNotice>) {
    let wired = wired(services);
    let tab = cx.new(|cx| SettingsTab::for_licence_screen(wired, actions.clone(), window, cx));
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

/// Look again after each automatic check, which may have found a version; and
/// draw the header again whenever the buttons change.
fn follow(services: &Services, actions: &Entity<UpdateActions>, cx: &mut App) {
    cx.observe(actions, |_, cx| cx.refresh_windows()).detach();
    let Some(watch) = &services.update_watch else {
        return; // a build from source
    };
    let (sender, checked) = async_channel::bounded(1);
    watch.subscribe(move || {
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
        let actions = self.actions.read(cx);
        let notice = actions.header()?;
        let progress = match notice.action {
            Some(Action::Wait) if actions.cancellable() => Progress::Downloading,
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

    fn cancel(&self, cx: &mut App) {
        self.actions.update(cx, UpdateActions::cancel);
    }

    fn reveal(&self, cx: &mut App) {
        self.settings.update(cx, SettingsTab::reveal_updates);
    }
}
