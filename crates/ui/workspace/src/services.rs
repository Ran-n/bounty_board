/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:03:38.924484
+ Revised: 	2026/12/20 13:05:19.472391
*/

//! What the window itself asks of the model: how the checks go, whether the app is licensed, and to be told when
//! either changes. The tabs ask for their own ([`crate::Parts`]).

use bounty_board_check::{
    Activity, Board, CheckLog, Scheduler, board::BoardWork, scheduler::SchedulerWork,
};
use bounty_board_core::{
    pictures::PictureReader,
    store::{StoreError, UnitOfWorkFactory},
};
use bounty_board_entries::{Arming, AutoEntries, EntryRules};
use bounty_board_licence::{Licence, LicenceChecks};
use bounty_board_players::Players;
use bounty_board_settings::{Browsers, SettingsRepository};
use bounty_board_update::UpdateInstall;
use std::sync::Arc;

/// Told of a change, on whatever thread made it.
pub type Told = Arc<dyn Fn() + Send + Sync>;

/// The model as the window uses it. Only [`log`](Self::log) waits on anything (the database), so it alone is called
/// off the UI thread.
pub trait ShellData: Send + Sync {
    /// What is being read now, and what is wrong.
    fn activity(&self) -> Activity;

    /// The last check and the unread alerts.
    fn log(&self) -> Result<CheckLog, StoreError>;

    /// Asks for a full check; [`activity`](Self::activity) says so at once.
    fn check_now(&self);

    /// Whether the tabs may be used.
    fn licensed(&self) -> bool;

    /// The app is licensed again: what waited runs.
    fn resume(&self);

    /// `told` whenever what the tabs show may have changed.
    fn on_change(&self, told: Told);

    /// `told` whenever the licence was looked at again.
    fn on_licence(&self, told: Told);
}

/// What the window is wired to.
#[derive(Clone)]
pub struct Services {
    pub data: Arc<dyn ShellData>,
    pub settings: Arc<dyn SettingsRepository>,
    pub browsers: Arc<Browsers>,
    /// What a picture without a saved copy is read with.
    pub pictures: Arc<dyn PictureReader>,
}

/// [`ShellData`] on the use cases.
pub struct FromModel<F> {
    pub board: Arc<Board<F>>,
    pub scheduler: Arc<Scheduler<F>>,
    pub auto_entries: Arc<AutoEntries<F>>,
    pub installs: UpdateInstall,
    pub licence: Arc<Licence>,
    pub licence_checks: Arc<LicenceChecks>,
}

impl<F> ShellData for FromModel<F>
where
    F: UnitOfWorkFactory + Clone + Send + Sync + 'static,
    F::Work: BoardWork + SchedulerWork + Players + Arming + EntryRules,
{
    fn activity(&self) -> Activity {
        Activity::of(&self.scheduler)
    }

    fn log(&self) -> Result<CheckLog, StoreError> {
        Ok(CheckLog {
            last_run: self.board.last_run()?,
            unread: self.board.unread_count()?,
            now: self.board.now(),
        })
    }

    fn check_now(&self) {
        self.scheduler.check_now();
    }

    fn licensed(&self) -> bool {
        self.licence.status().licensed()
    }

    fn resume(&self) {
        self.scheduler.resume();
    }

    fn on_change(&self, told: Told) {
        let (entries, installs) = (Arc::clone(&told), Arc::clone(&told));
        self.scheduler.subscribe(move || told());
        self.auto_entries.subscribe(Box::new(move || entries()));
        self.installs.subscribe(move || installs());
    }

    fn on_licence(&self, told: Told) {
        self.licence_checks.subscribe(Arc::new(move |_| told()));
    }
}
