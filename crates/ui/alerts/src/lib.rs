/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:46:38.725255
+ Revised: 	2026/12/23 15:00:27.486570
*/

//! The Alerts tab: the log of every alert sent, the newest first, with how each channel delivered it. An entry opens in
//! place to show its whole text, and which are open is remembered between runs. "Mark all read" and "Send test
//! notification" run in the background, each button dimmed meanwhile. What a mark and a chip say is
//! `bounty_board_alerts::log_view`'s; here it is read ([`services`]), drawn (`draw`) and kept.

mod draw;
#[cfg(feature = "test-driver")]
mod inspect;
pub mod services;
#[cfg(test)]
mod tests;

pub use services::{AlertsData, FromModel, Services};

use bounty_board_alerts::{
    DispatchResult, NotificationRecord,
    delivery_words::{PlayerNames, test_result},
    log_view::OpenAlerts,
};
use bounty_board_core::{failures::unexpected_failure_text, store::StoreError};
use bounty_board_i18n::{t, tn};
use bounty_board_players::PlayerError;
use bounty_board_settings::ViewState;
use bounty_board_ui_shared::{
    Loader,
    background::{self, Failures, Job, JobError},
    controls::CardList,
    messages,
    settings::{Saved, save},
    tab::{Request, Tab},
};
use gpui::{Context, EventEmitter, ListState, Window};
use services::Log;
use std::{collections::BTreeSet, sync::Arc};

const TEST_THREAD: &str = "bounty-board-alerts-test";
const MARK_THREAD: &str = "bounty-board-alerts-read";

pub struct AlertsTab {
    services: Services,
    /// As last read, the newest first.
    records: Vec<NotificationRecord>,
    /// Who each player ID in a delivery is, read with the log.
    names: PlayerNames,
    open: OpenAlerts,
    /// "Mark all read" is being written: its button stays dimmed until it is.
    marking: bool,
    /// The test is being sent: its button stays dimmed until it is.
    testing: bool,
    scroll: ListState,
    loader: Loader<Self, (), Log>,
}

impl AlertsTab {
    pub fn new(services: Services, _: &mut Window, _: &mut Context<Self>) -> Self {
        let open = OpenAlerts::new(&services.settings.current().view.alerts.open);
        let data = Arc::clone(&services.data);
        Self {
            records: Vec::new(),
            names: PlayerNames::new(),
            open,
            marking: false,
            testing: false,
            scroll: CardList::state(0),
            loader: Loader::new("the alerts", move |()| Log::read(&*data), Self::show),
            services,
        }
    }

    fn show(&mut self, log: Log, cx: &mut Context<Self>) {
        self.records = log.records;
        self.names = log.names;
        self.measure_again();
        cx.notify();
    }

    /// The entries are other ones, or one opened or closed: every height is measured again, where the list was.
    fn measure_again(&self) {
        let top = self.scroll.logical_scroll_top();
        self.scroll.reset(self.records.len());
        self.scroll.scroll_to(top);
    }

    /// The IDs in the log, once it was read.
    fn existing(&self) -> Option<BTreeSet<i64>> {
        let ids = self.records.iter().map(|record| record.id);
        self.loader.loaded().then(|| ids.collect())
    }

    /// Open the entry, or close it; a change that can't be saved is taken back.
    fn toggle(&mut self, id: i64, cx: &mut Context<Self>) {
        self.open.toggle(id);
        let open = self.open.remembered(self.existing().as_ref());
        let saved = save(
            &*self.services.settings,
            |settings| settings.view.alerts.open.clone_from(&open),
            cx,
        );
        if saved == Saved::No {
            self.open.toggle(id);
        }
        self.measure_again();
        cx.notify();
    }

    /// Mark every alert read in the background, the button dimmed meanwhile; then say how many, and read again.
    fn mark_all_read(&mut self, cx: &mut Context<Self>) {
        if self.marking {
            return;
        }
        self.marking = true;
        cx.notify();
        let data = Arc::clone(&self.services.data);
        // writing the app's own data has no failure of its own to foresee
        let job = Job::new(MARK_THREAD)
            .failures(Failures::Bugs)
            .awaited_at_quit();
        background::run(job, cx, move || data.mark_all_read(), Self::marked);
    }

    fn marked(&mut self, marked: Result<i64, JobError<StoreError>>, cx: &mut Context<Self>) {
        self.marking = false;
        match marked {
            Ok(count) => {
                messages::show(tn("alerts.marked_read", count, &[]), cx);
                cx.emit(Request::RefreshHeader);
            }
            Err(error) => messages::error(error.text(|error| unexpected_failure_text(error)), cx),
        }
        cx.notify();
        self.refresh(cx);
    }

    /// Send the test in the background (e-mail and Telegram can take a while), the button dimmed meanwhile.
    fn send_test(&mut self, cx: &mut Context<Self>) {
        if self.testing {
            return;
        }
        self.testing = true;
        cx.notify();
        let data = Arc::clone(&self.services.data);
        let work = move || -> Result<(DispatchResult, PlayerNames), PlayerError> {
            Ok((data.send_test()?, data.player_names()?))
        };
        // sending is the dispatcher's, which logs each channel's failure itself
        let job = Job::new(TEST_THREAD).failures(Failures::Bugs);
        background::run(job, cx, work, Self::tested);
    }

    fn tested(
        &mut self,
        sent: Result<(DispatchResult, PlayerNames), JobError<PlayerError>>,
        cx: &mut Context<Self>,
    ) {
        self.testing = false;
        match sent {
            Ok((result, names)) => {
                messages::outcome(test_result(&result, &t("alerts.no_channel"), &names), cx);
                self.refresh(cx);
                cx.emit(Request::RefreshHeader);
            }
            Err(error) => messages::error(error.text(|error| unexpected_failure_text(error)), cx),
        }
        cx.notify();
    }
}

impl EventEmitter<Request> for AlertsTab {}

impl Tab for AlertsTab {
    /// Reads the log again; the entries on screen stay until it arrives.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.loader.request((), cx);
    }

    fn save_into(&self, view: &mut ViewState) {
        view.alerts.open = self.open.remembered(self.existing().as_ref());
    }
}
