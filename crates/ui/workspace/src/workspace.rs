/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:03:38.983752
+ Revised: 	2026/12/22 18:30:56.020316
*/

//! The window's state: which tab is open, what the header says, whether the tabs may be used, and where the window
//! is. Tabs ask it for what is outside them ([`Request`]); what the model changes by itself arrives as [`News`].

mod draw;
#[cfg(feature = "test-driver")]
pub(crate) mod driven;
mod locked;
mod news;
mod saving;
#[cfg(test)]
mod tests;

use crate::{
    parts::{Acted, AnyLock, AnyTab, MakeLock, MakeParts, OnOpen, Parts},
    services::Services,
};
use bounty_board_check::CheckLog;
use bounty_board_core::{store::StoreError, words::maps_link};
use bounty_board_i18n::t;
use bounty_board_settings::{
    Border, Fills, Frame, SettingsRepository, view_state::WindowPlacement,
};
use bounty_board_ui_shared::{
    Loader, Runner,
    fields::finish_editing,
    links, messages,
    settings::save,
    tab::{MapTarget, Request, TabId, Taken},
    theme::Brightness,
};
use gpui::{Context, Keystroke, Subscription, Window};
use std::sync::Arc;

pub(crate) const TARGET: &str = "bounty_board::window";

/// Whether the window can be put away into the tray and found again there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tray {
    /// The header has "Hide to tray", and closing the window hides it when the setting says so.
    Shown,
    None,
}

/// What the window is made of.
pub struct Setup {
    pub services: Services,
    /// Whether the window takes the keyboard when it is brought back: a test driver's never does.
    pub runner: Runner,
    /// What the app does as the window opens, licensed or not ("Updated to", the clean-up after an update).
    pub on_open: OnOpen,
    pub make_parts: MakeParts,
    pub make_lock: MakeLock,
    pub tray: Tray,
    /// The look a test asks for, whatever the system's.
    pub appearance: Option<Brightness>,
}

pub struct Workspace {
    services: Services,
    make_parts: MakeParts,
    /// Made the first time the app is licensed; kept, out of sight, when it no longer is.
    parts: Option<Parts>,
    /// Shown instead of the tabs while the app isn't licensed.
    lock: Box<dyn AnyLock>,
    /// The licence screen, or the Settings opened from it.
    locked_page: locked::LockedPage,
    licensed: bool,
    tray: Tray,
    runner: Runner,
    open: TabId,
    /// What the header reads of the database, as last read; none until the first read.
    log: Option<CheckLog>,
    log_loader: Loader<Self, (), CheckLog>,
    /// Where the window is, saved when it is put away.
    placement: WindowPlacement,
    /// Where it opened, and whether it filled the screen: until it is moved from there, what was remembered stays.
    opened_at: Option<(Frame, Fills)>,
    /// What Windows is asked of the window, and told.
    asks: Asks,
    theme_id: String,
    language: &'static str,
    /// The look a test asks for, whatever the system's.
    forced: Option<Brightness>,
    /// The window is going: nothing more is shown or asked.
    leaving: bool,
    /// Opened out of sight and not shown since.
    never_shown: bool,
    heard: Vec<Subscription>,
    /// Says that the licence is to be looked at again, as the daily check does.
    licence_news: Option<crate::services::Told>,
}

/// What Windows is asked of the window and told; gpui's own test windows have nothing to ask about.
pub(crate) struct Asks {
    pub(crate) is_minimized: fn(&Window) -> bool,
    /// Hides and shows the window.
    pub(crate) put: fn(&Window, crate::visibility::Put),
    /// The window's frame, as Windows draws it.
    pub(crate) border: fn(&Window) -> Border,
}

impl Default for Asks {
    fn default() -> Self {
        Self {
            is_minimized: crate::visibility::is_minimized,
            put: crate::visibility::set,
            border: crate::placing::border_of,
        }
    }
}

/// Reads what the header says of the database.
fn log_loader(services: &Services) -> Loader<Workspace, (), CheckLog> {
    let data = Arc::clone(&services.data);
    let read = move |()| -> Result<CheckLog, StoreError> { data.log() };
    let show = |workspace: &mut Workspace, log, cx: &mut Context<Workspace>| {
        workspace.log = Some(log);
        cx.notify();
    };
    Loader::new("the check log", read, show)
}

impl Workspace {
    /// The window's view, its first tab read. `placement` is where the window opened.
    pub fn new(
        setup: Setup,
        placement: WindowPlacement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let Setup {
            services,
            on_open,
            make_parts,
            make_lock,
            tray,
            appearance,
            runner,
        } = setup;
        let settings = services.settings.current();
        on_open(window, cx);
        let mut workspace = Self {
            lock: make_lock(window, cx),
            locked_page: locked::LockedPage::Licence,
            make_parts,
            parts: None,
            licensed: services.data.licensed(),
            tray,
            runner,
            open: TabId::from_key(&settings.view.tab).unwrap_or(TabId::Regionals),
            log: None,
            log_loader: log_loader(&services),
            placement,
            opened_at: None,
            asks: Asks::default(),
            theme_id: settings.theme.clone(),
            language: bounty_board_i18n::language(),
            forced: appearance,
            leaving: false,
            never_shown: false,
            heard: Vec::new(),
            licence_news: None,
            services,
        };
        workspace.start(window, cx);
        workspace
    }

    /// Hear of what changes, follow the window, put the theme on, and open the tabs when the app may be used.
    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.listen(window, cx);
        self.hear_locked_settings(window, cx);
        self.watch_window(window, cx);
        self.apply_theme(window, cx);
        if self.licensed {
            self.open_tabs(window, cx);
        }
    }

    /// The tabs come on screen: made the first time, and the open one read.
    fn open_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.parts.is_none() {
            let parts = (self.make_parts)(window, cx);
            for tab in &parts.tabs {
                let heard = tab.heard_by(window, cx);
                self.heard.push(heard);
            }
            self.parts = Some(parts);
        }
        self.show_tab(self.open, cx);
    }

    /// Whether the tabs may be used.
    pub(crate) fn licensed(&self) -> bool {
        self.licensed
    }

    fn tab(&self) -> Option<&dyn AnyTab> {
        let tabs = &self.parts.as_ref()?.tabs;
        let open = tabs.iter().find(|tab| tab.id() == self.open);
        open.map(AsRef::as_ref)
    }

    /// Open `tab` and read it again; whatever was open keeps its state, out of sight.
    fn show_tab(&mut self, tab: TabId, cx: &mut Context<Self>) {
        self.open = tab;
        if let Some(tab) = self.tab() {
            tab.refresh(cx);
        }
        self.refresh_status(cx);
        cx.notify();
    }

    /// [`show_tab`](Self::show_tab), remembered for the next start. What is being typed in the tab shown until then is
    /// saved first: the other one may read it.
    pub(crate) fn go_to(&mut self, tab: TabId, cx: &mut Context<Self>) {
        if tab != self.open {
            finish_editing(cx);
        }
        // gpui tells the field's view that it was left only once this update is over.
        let workspace = cx.entity();
        cx.defer(move |cx| {
            workspace.update(cx, |workspace, cx| {
                workspace.show_tab(tab, cx);
                workspace.save(|settings| settings.view.tab = tab.key().to_owned(), cx);
            });
        });
    }

    /// Change a setting; a refusal is told as a message, and nothing else depends on it.
    fn save(
        &self,
        change: impl FnMut(&mut bounty_board_settings::Settings),
        cx: &mut Context<Self>,
    ) {
        let settings: &dyn SettingsRepository = &*self.services.settings;
        let _told_already = save(settings, change, cx);
    }

    /// Read again what the open tab shows, unless it is edited in place, and the header.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.tab()
            && tab.refreshes_itself(cx)
        {
            tab.refresh(cx);
        }
        self.refresh_status(cx);
    }

    /// The header: the scheduler's state as it is now, and the log's figures once they are read again.
    fn refresh_status(&mut self, cx: &mut Context<Self>) {
        self.log_loader.clone().request((), cx);
        cx.notify();
    }

    fn check_now(&mut self, cx: &mut Context<Self>) {
        tracing::info!(target: TARGET, "check requested from the UI");
        self.services.data.check_now();
        self.refresh_status(cx);
    }

    /// Do what a tab asks of the window.
    pub(crate) fn act_on(&mut self, asked: &Request, cx: &mut Context<Self>) {
        if !self.licensed && !locked::may_ask(asked) {
            tracing::info!(target: TARGET, ?asked, "not done: the app isn't licensed");
            return;
        }
        match asked {
            Request::ShowOnMap(target) => self.show_on_map(target, cx),
            Request::PickHomeOnMap => {
                if let Some(parts) = &self.parts {
                    parts.map.pick_home(cx);
                }
                self.go_to(TabId::Map, cx);
            }
            Request::OpenUpdates => self.open_updates(cx),
            Request::RefreshHeader => self.refresh_status(cx),
            Request::CheckNow => self.check_now(cx),
            Request::FollowLicence => self.follow_licence(),
        }
    }

    /// The licence was checked outside the daily check: look at it as after that one, on the window's own loop.
    fn follow_licence(&self) {
        match &self.licence_news {
            Some(tell) => tell(),
            None => {
                tracing::error!(target: TARGET, "the licence was checked before the window listens: not followed")
            }
        }
    }

    /// The Map tab looking at `target`; Google Maps when nobody knows where it is.
    fn show_on_map(&mut self, target: &MapTarget, cx: &mut Context<Self>) {
        let (located, address, unknown) = match target {
            MapTarget::Tournament {
                located, address, ..
            } => (*located, address, "shell.venue_not_on_map"),
            MapTarget::Store {
                located, address, ..
            } => (*located, address, "shell.store_not_on_map"),
        };
        if !located {
            messages::show(t(unknown), cx);
            links::open(&self.services.browsers, &maps_link(address), cx);
            return;
        }
        if let Some(parts) = &self.parts {
            parts.map.focus(target, cx);
        }
        self.go_to(TabId::Map, cx);
    }

    /// The Settings tab at its Updates section; the Settings of the licence screen while locked.
    fn open_updates(&mut self, cx: &mut Context<Self>) {
        if !self.licensed {
            self.reveal_locked_updates(cx);
            return;
        }
        if let Some(parts) = &self.parts {
            parts.updates.reveal(cx);
        }
        self.go_to(TabId::Settings, cx);
    }

    /// Install, or restart to update, straight from the header when the app can; else the Updates section (release
    /// notes, and why an install failed).
    fn click_update(&mut self, cx: &mut Context<Self>) {
        tracing::info!(target: TARGET, "new-version notice clicked");
        let acted = self.update_notice().map(|notice| notice.act(cx));
        if acted == Some(Acted::No) {
            self.open_updates(cx);
        }
        cx.notify();
    }

    /// Cancel beside the notice: the download under way stops, and the notice offers Install again.
    fn cancel_update(&mut self, cx: &mut Context<Self>) {
        tracing::info!(target: TARGET, "cancel beside the new-version notice clicked");
        if let Some(notice) = self.update_notice() {
            notice.cancel(cx);
        }
        cx.notify();
    }

    /// A key nothing in the window took goes to the tab shown, and to no other.
    fn hear_key(&mut self, key: &Keystroke, cx: &mut Context<Self>) {
        if !self.licensed {
            self.hear_locked_key(key, cx);
            return;
        }
        let taken = self.tab().map(|tab| tab.on_key(key, cx));
        if taken == Some(Taken::Yes) {
            tracing::debug!(target: TARGET, "key {} taken by the {} tab", key.key, self.open.key());
            cx.notify();
        }
    }

    /// The licence was looked at again: follow what it says now.
    fn apply_licence(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let licensed = self.services.data.licensed();
        cx.notify(); // what Settings says of it, even when it holds as it did
        if licensed == self.licensed {
            return; // the background check and an activation can both report the same
        }
        if licensed {
            tracing::info!(target: TARGET, "licensed: opening the tabs");
            self.licensed = true;
            self.locked_page = locked::LockedPage::Licence; // the next lock starts at the licence screen again
            self.open_tabs(window, cx);
            self.services.data.resume();
        } else {
            tracing::warn!(target: TARGET, "the licence no longer holds: showing the licence screen");
            self.persist(cx); // what is typed, the tabs' filters and the open tab, as they are now
            self.licensed = false;
            self.lock.focus(window, cx); // the key can be typed at once
            self.uncover(window); // alerts stopped: say why, even from the tray
        }
        cx.notify();
    }
}
