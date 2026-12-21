/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:11.668023
+ Revised: 	2026/12/20 15:58:11.668023
*/

//! What the licence screen asks of the model.

use bounty_board_licence::{
    Licence, LicenceCheckFailed, LicenceChecks, LicenceStatus, LicenceStoreError,
};
use std::sync::Arc;

/// Told of a change, on whatever thread made it.
pub type Told = Arc<dyn Fn() + Send + Sync>;

/// The licence as the screen uses it. [`activate`](Self::activate) and [`check`](Self::check) go to the licence server
/// and are called from background jobs, which also catch the panics both document.
pub trait LicenceData: Send + Sync {
    /// Where the licence stands, without going online.
    fn status(&self) -> LicenceStatus;

    fn activate(&self, typed_key: &str) -> Result<LicenceStatus, LicenceStoreError>;

    fn check(&self) -> Result<LicenceStatus, LicenceCheckFailed>;

    /// `told` whenever the daily check found the licence to stand otherwise.
    fn on_change(&self, told: Told);
}

/// [`LicenceData`] on the use cases.
pub struct FromModel {
    pub licence: Arc<Licence>,
    pub checks: Arc<LicenceChecks>,
}

impl LicenceData for FromModel {
    fn status(&self) -> LicenceStatus {
        self.licence.status()
    }

    fn activate(&self, typed_key: &str) -> Result<LicenceStatus, LicenceStoreError> {
        self.licence.activate(typed_key)
    }

    fn check(&self) -> Result<LicenceStatus, LicenceCheckFailed> {
        self.licence.check()
    }

    fn on_change(&self, told: Told) {
        self.checks.subscribe(Arc::new(move |_| told()));
    }
}

/// What the screen is wired to.
#[derive(Clone)]
pub struct Services {
    pub data: Arc<dyn LicenceData>,
}
