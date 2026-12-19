/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:10.020697
+ Revised: 	2026/12/19 22:51:10.020697
*/

//! What Python's tests monkeypatched, as stand-ins that pass to the real piece unless a test sets a replacement:
//! the dispatcher, the site check, the timed alerts, a lookup and the new-version check.

use super::uow::locked;
use crate::check_site::{CheckReport, SiteCheck};
use crate::outlet::{AlertOutlet, TimedSource};
use crate::scheduler::VersionCheck;
use bounty_board_alerts::Alert;
use bounty_board_core::stop::StopSignal;
use bounty_board_core::store::StoreError;
use jiff::Timestamp;
use std::sync::{Arc, Mutex};

/// What sends alerts in place of the dispatcher.
type Dispatch = Arc<dyn Fn(Vec<Alert>) -> Result<(), StoreError> + Send + Sync>;
/// What runs in place of the site check.
type Run = Arc<dyn Fn() -> Result<CheckReport, StoreError> + Send + Sync>;
/// What says which timed alerts are due in place of the real ones.
type Due = Arc<dyn Fn() -> Result<Vec<Alert>, StoreError> + Send + Sync>;

/// The dispatcher, or a test's replacement.
pub struct SwitchOutlet {
    pub real: Arc<dyn AlertOutlet>,
    pub replaced: Mutex<Option<Dispatch>>,
}

impl SwitchOutlet {
    pub fn replace(
        &self,
        dispatch: impl Fn(Vec<Alert>) -> Result<(), StoreError> + Send + Sync + 'static,
    ) {
        *locked(&self.replaced) = Some(Arc::new(dispatch));
    }
}

impl AlertOutlet for SwitchOutlet {
    fn dispatch(&self, alerts: Vec<Alert>) -> Result<(), StoreError> {
        let replaced = locked(&self.replaced).clone();
        match replaced {
            Some(dispatch) => dispatch(alerts),
            None => self.real.dispatch(alerts),
        }
    }

    fn record(&self, alerts: &[Alert]) -> Result<(), StoreError> {
        self.real.record(alerts)
    }
}

/// The site check, or a test's replacement.
pub struct SwitchCheck {
    pub real: Arc<dyn SiteCheck>,
    pub replaced: Mutex<Option<Run>>,
}

impl SwitchCheck {
    pub fn replace(
        &self,
        run: impl Fn() -> Result<CheckReport, StoreError> + Send + Sync + 'static,
    ) {
        *locked(&self.replaced) = Some(Arc::new(run));
    }

    pub fn restore(&self) {
        *locked(&self.replaced) = None;
    }
}

impl SiteCheck for SwitchCheck {
    fn run(&self) -> Result<CheckReport, StoreError> {
        let replaced = locked(&self.replaced).clone();
        match replaced {
            Some(run) => run(),
            None => self.real.run(),
        }
    }
}

/// The timed alerts, or a test's replacement.
pub struct SwitchDue {
    pub real: Arc<dyn TimedSource>,
    pub replaced: Mutex<Option<Due>>,
}

impl SwitchDue {
    pub fn replace(
        &self,
        due: impl Fn() -> Result<Vec<Alert>, StoreError> + Send + Sync + 'static,
    ) {
        *locked(&self.replaced) = Some(Arc::new(due));
    }
}

impl TimedSource for SwitchDue {
    fn due(&self) -> Result<Vec<Alert>, StoreError> {
        let replaced = locked(&self.replaced).clone();
        match replaced {
            Some(due) => due(),
            None => self.real.due(),
        }
    }
}

/// What a lookup does in place of the real one.
pub type LookupStandIn = Arc<dyn Fn(&StopSignal) -> Result<usize, StoreError> + Send + Sync>;

/// A lookup's replacement, when a test sets one.
#[derive(Default)]
pub struct LookupSlot(Mutex<Option<LookupStandIn>>);

impl LookupSlot {
    pub fn replace(
        &self,
        run: impl Fn(&StopSignal) -> Result<usize, StoreError> + Send + Sync + 'static,
    ) {
        *locked(&self.0) = Some(Arc::new(run));
    }

    pub fn get(&self) -> Option<LookupStandIn> {
        locked(&self.0).clone()
    }
}

/// The new-version check a test plugs in (none by default, as in Python's `wired`).
#[derive(Default)]
pub struct SwitchVersions(pub Mutex<Option<Arc<dyn VersionCheck>>>);

impl VersionCheck for SwitchVersions {
    fn due(&self, now: Timestamp) -> bool {
        let checker = locked(&self.0).clone();
        checker.is_some_and(|c| c.due(now))
    }

    fn check(&self) {
        let checker = locked(&self.0).clone();
        if let Some(checker) = checker {
            checker.check();
        }
    }
}
