/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:45.517305
+ Revised: 	2026/12/21 16:53:04.727657
*/

//! The adapters of a person's run, as the Python app's `bootstrap/container.py` wires them: one HTTP client for every
//! service, the data folder's files, the credential store, the registry and Windows itself. [`open`] is what a
//! person's start calls; [`Adapters::reaching`] builds the same on a [`Reach`] of the caller's, which the tests point
//! at this computer only (a proxy that answers nothing, a registry and a credential store of their own).

mod naming;
mod pc;
mod people;
#[cfg(test)]
pub(crate) mod tests;
mod web;

pub use naming::{LICENCE_FILE, LICENCE_PRODUCT, device_name, platform_name};

use super::{Adapters, BuildError, Halt, Services, build};
use crate::paths::DataFolder;
use bounty_board_check::scheduler::TICK;
use bounty_board_clavren::{NeedsWindows, NotHttps, keys::KeyError};
use bounty_board_core::clock::{Clock, SystemClock};
use bounty_board_http::{Client, Route};
use bounty_board_official_site::HttpTicketPages;
use bounty_board_sign_in::PageWindow;
use bounty_board_vault::KeyringBackend;
use bounty_board_windows::{Packaged, Registry, app_version};
use std::{ffi::OsString, sync::Arc};

/// Reads an environment variable of the run.
pub type Variables = Arc<dyn Fn(&str) -> Option<OsString> + Send + Sync>;

/// How a run reaches what is outside the app.
#[derive(Clone)]
pub struct Reach {
    /// How the client goes out: through the proxy the variables name, in a person's run.
    pub route: Route,
    /// Start at logon, the browsers, the installer's entry.
    pub registry: Arc<dyn Registry>,
    /// The credential store (`NoKeyring` is none at all: every secret fails to save, saying so).
    pub keyring: Arc<dyn KeyringBackend>,
    pub variables: Variables,
    /// How this copy was built and started.
    pub packaged: Packaged,
    /// Clavren's address.
    pub licence_server: String,
}

impl Reach {
    /// The real ones: the proxy variables, Windows' registry and Credential Manager, this process's environment.
    #[cfg(windows)]
    pub fn system() -> Self {
        Self {
            route: Route::Environment,
            registry: Arc::new(bounty_board_windows::registry::WinRegistry::new()),
            keyring: bounty_board_vault::keyring_choice(),
            variables: Arc::new(|name: &str| std::env::var_os(name)),
            packaged: Packaged::detect(),
            licence_server: bounty_board_clavren::LICENCE_SERVER.to_owned(),
        }
    }
}

/// Why the real adapters could not be made.
#[derive(Debug, thiserror::Error)]
pub enum RealError {
    #[error("the HTTP client can't be made: {0}")]
    Http(#[from] bounty_board_http::Error),
    #[error(transparent)]
    LicenceServer(#[from] NotHttps),
    #[error(transparent)]
    LicenceStore(#[from] NeedsWindows),
    #[error("the licence server's keys can't be read: {0}")]
    LicenceKeys(#[from] KeyError),
    #[error(transparent)]
    Build(#[from] BuildError),
}

/// What every adapter is made on: the data folder, the one client, and the reach.
pub struct Ground<'a> {
    pub folder: &'a DataFolder,
    pub client: Client,
    pub reach: &'a Reach,
}

impl Adapters {
    /// A person's adapters on the data in `folder`, in the system's language unless the settings name another.
    #[cfg(windows)]
    pub fn real(folder: &DataFolder) -> Result<Self, RealError> {
        use bounty_board_windows::system_locale::{System, system_locale_tag};
        let mut adapters = Self::reaching(folder, &Reach::system())?;
        adapters.system_language = Some(system_locale_tag(&System));
        Ok(adapters)
    }

    /// The real adapters, reaching out as `reach` says. Nothing is read or started yet.
    pub fn reaching(folder: &DataFolder, reach: &Reach) -> Result<Self, RealError> {
        let ground = Ground {
            folder,
            client: Client::new(&reach.route)?,
            reach,
        };
        Ok(Self::on(&ground)?.adapters)
    }

    /// The real adapters on `ground`, with the page window they share.
    fn on(ground: &Ground<'_>) -> Result<Made, RealError> {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let window = Arc::new(web::page_window(ground));
        let pages = Arc::new(web::ticket_pages(&ground.client, window.clone()));
        let vault = people::vault(ground);
        let pictures = pc::pictures(ground);
        let adapters = Self {
            sources: web::sources(ground, pages.clone()),
            accounts: people::accounts(ground, vault.clone(), clock.clone())?,
            channels: people::channels(ground, &vault, &pictures),
            pictures,
            system: pc::system(ground),
            licence_config: naming::licence_config(&ground.reach.variables),
            version: app_version().to_owned(),
            tick: TICK,
            system_language: None,
            halts: halts(&ground.client, window.clone()),
            clock,
        };
        Ok(Made {
            adapters,
            window,
            pages,
        })
    }
}

/// The adapters, and the page window and the ticket pages they share, which the tests look at.
struct Made {
    adapters: Adapters,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "only the tests look at the page window the adapters share"
        )
    )]
    window: Arc<PageWindow>,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "only the tests look at the ticket pages the adapters share"
        )
    )]
    pages: Arc<HttpTicketPages>,
}

/// Python's order, before the scheduler stops: the page window first, so a lookup waiting on it returns, then the
/// waits before a read is tried again.
fn halts(client: &Client, window: Arc<PageWindow>) -> Vec<Halt> {
    let stopper = client.stopper().clone();
    vec![
        Halt {
            name: "page window",
            run: Arc::new(move || window.close()),
        },
        Halt {
            name: "read retries",
            run: Arc::new(move || stopper.stop()),
        },
    ]
}

/// The app's use cases on a person's data in `folder` ([`Adapters::real`]).
#[cfg(windows)]
pub fn open(folder: &DataFolder) -> Result<Services, RealError> {
    Ok(build(folder, Adapters::real(folder)?)?)
}

/// The app's use cases on a person's data in `folder`, reaching out as `reach` says ([`Adapters::reaching`]): what
/// [`open`] builds, on a reach of the caller's.
pub fn open_on(folder: &DataFolder, reach: &Reach) -> Result<Services, RealError> {
    Ok(build(folder, Adapters::reaching(folder, reach)?)?)
}

/// Off Windows there is nothing to run the app on.
#[cfg(not(windows))]
pub fn open(_folder: &DataFolder) -> Result<Services, RealError> {
    Err(RealError::LicenceStore(NeedsWindows))
}
