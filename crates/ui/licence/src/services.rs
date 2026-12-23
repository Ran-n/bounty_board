/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:11.668023
+ Revised: 	2026/12/22 16:02:36.795747
*/

//! What the licence screen asks of the model.

use bounty_board_licence::{
    Licence, LicenceCheckFailed, LicenceChecks, LicenceStatus, LicenceStoreError,
};
use gpui::App;
use std::{rc::Rc, sync::Arc};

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

    /// The licence server's page that says how to get a key for this app, if there is one.
    fn apply_page(&self) -> Option<String> {
        None
    }
}

/// The licence server's page that says how to get a key; the app asks for none itself.
const APPLY_PAGE: &str = "https://clavren.breren.com/apply";

/// [`APPLY_PAGE`] for `licence`'s product.
pub fn apply_page(licence: &Licence) -> String {
    format!("{APPLY_PAGE}?product={}", licence.config().product)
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

    fn apply_page(&self) -> Option<String> {
        Some(apply_page(&self.licence))
    }
}

/// What the screen is wired to.
#[derive(Clone)]
pub struct Services {
    pub data: Arc<dyn LicenceData>,
}

/// Opens a link: in the browser picked in Settings, once the screen is told of it
/// ([`LicenceScreen::set_link_opener`](crate::LicenceScreen::set_link_opener)).
pub type OpenLink = Rc<dyn Fn(&str, &mut App)>;
