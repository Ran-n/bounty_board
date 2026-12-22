/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:45.670517
+ Revised: 	2026/12/22 02:54:17.033155
*/

//! Ported from `tests/bootstrap/test_container.py`: the real composition wires a working app on a fresh data folder
//! without going online, and the shutdown stops what works behind the window and lets every resource go, safely
//! more than once. Every run here reaches this computer only: the client goes through a proxy that answers nothing
//! (or straight to a local server), the registry and the credential store are none, and nothing is started that
//! the test doesn't stop.

mod closing;
mod licensing;
mod scratch;
mod wiring;

use super::{Ground, Names, Reach, Variables};
use crate::{
    composition::{self, Adapters, Services},
    one_language::Scratch,
    paths::DataFolder,
    shutdown::Shutdown,
};
use bounty_board_http::{Client, Route};
use bounty_board_releases::{GITLAB_RELEASES_ENV, RELEASES_ENV};
use bounty_board_vault::NoKeyring;
use bounty_board_windows::{Packaged, RegKey, Registry, registry::missing};
use std::{collections::HashMap, ffi::OsString, io, sync::Arc, time::Duration};

/// Nothing answers here: every request through it fails at once.
pub(crate) const DEAD: &str = "http://127.0.0.1:9";
pub(super) const WAIT: Duration = Duration::from_secs(10);

/// A registry with nothing in it, which refuses every change: nothing here may write the user's.
struct NoRegistry;

impl Registry for NoRegistry {
    fn read(&self, _: RegKey<'_>, _: &str) -> io::Result<String> {
        Err(missing())
    }

    fn write(&self, _: RegKey<'_>, _: &str, _: &str) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "no registry in the tests",
        ))
    }

    fn delete(&self, _: RegKey<'_>, _: &str) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "no registry in the tests",
        ))
    }

    fn subkeys(&self, _: RegKey<'_>) -> io::Result<Vec<String>> {
        Err(missing())
    }
}

/// `pairs` as the run's environment.
pub(crate) fn variables(pairs: &[(&str, &str)]) -> Variables {
    let set: HashMap<String, OsString> = pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), OsString::from(value)))
        .collect();
    Arc::new(move |name: &str| set.get(name).cloned())
}

/// A run that reaches nothing outside this computer, run from source.
pub(crate) fn nowhere() -> Reach {
    Reach {
        route: Route::Proxy(DEAD.to_owned()),
        registry: Arc::new(NoRegistry),
        keyring: Arc::new(NoKeyring),
        variables: variables(&[
            (RELEASES_ENV, "http://127.0.0.1:9/latest.json"),
            (GITLAB_RELEASES_ENV, "http://127.0.0.1:9/gitlab.json"),
        ]),
        packaged: Packaged::new(None, std::env::current_exe().ok()),
        licence_server: DEAD.to_owned(),
        names: Names::scratch("nowhere"),
    }
}

/// The app wired on `reach` in `folder`, with the client and the page window it was given.
pub(super) struct Built {
    pub services: Services,
    pub client: Client,
    pub window: Arc<bounty_board_sign_in::PageWindow>,
    pub pages: Arc<bounty_board_official_site::HttpTicketPages>,
}

pub(super) fn built_on(folder: &DataFolder, reach: &Reach) -> Built {
    let client = Client::new(&reach.route).expect("a client");
    let ground = Ground {
        folder,
        client: client.clone(),
        reach,
    };
    let made = Adapters::on(&ground).expect("the adapters");
    let services = composition::build(folder, made.adapters).expect("built");
    Built {
        services,
        client,
        window: made.window,
        pages: made.pages,
    }
}

/// A scratch data folder, the language held while it lasts ([`Scratch`]): the app built on it follows the settings'.
pub(crate) fn scratch() -> (Scratch, DataFolder) {
    let scratch = Scratch::make();
    let folder = DataFolder::at(scratch.path().join("data")).expect("the data folder");
    (scratch, folder)
}

/// The shutdown of `services`, as the app holds it.
pub(super) fn held(services: &Services) -> Shutdown {
    let shutdown = Shutdown::new();
    composition::hold(services, &shutdown);
    shutdown
}

/// The steps of the services' close that ran, in their order, from the shutdown's log.
pub(super) fn steps_run(log: &str) -> Vec<String> {
    log.lines()
        .filter(|line| line.contains(" released "))
        .filter_map(|line| line.split("step=").nth(1))
        .map(|step| step.trim_matches('"').to_owned())
        .collect()
}
