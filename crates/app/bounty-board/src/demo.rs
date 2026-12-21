/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:19.984379
+ Revised: 	2026/12/20 23:23:57.306848
*/

//! The app on a made-up world, for the UI tests (`--test-driver`): the real window, use cases, database and settings
//! file, in a scratch folder, with a made-up stand-in for everything that reaches outside it. Nothing is read from
//! the web, sent, opened, or written to the registry or the credential store; what would have been is written down
//! instead, in [`outside::FILE`] of that folder. This module is in no build for the user (feature `test-driver`).
//!
//! The clock stands still at 2026-10-04 10:00 UTC, so what the window shows doesn't depend on the day. A folder is
//! filled the first time (`Demo::fill`): two checks, so that every tab has something to show, changes and alerts
//! included. A test varies the world with [`Twist`]s.

pub mod accounts;
mod data;
pub mod outside;
pub mod pc;
mod pictures;
#[cfg(test)]
mod tests;
mod web;

use crate::{
    composition::{self, Adapters, BuildError, Pictures, Services},
    paths::DataFolder,
};
use bounty_board_core::{
    store::StoreError,
    testing::{FakeClock, start},
};
use bounty_board_entries::EntryError;
use bounty_board_licence::testing::{LicenceWorld, licence_config};
use bounty_board_players::PlayerError;
use bounty_board_settings::SettingsLocked;
use jiff::SignedDuration;
use outside::{Noted, Outside};
use std::{path::PathBuf, sync::Arc, time::Duration};
use web::Web;

/// Names the [`Twist`]s of a run, a comma between two.
pub const TWISTS_ENV: &str = "BOUNTY_BOARD_TEST_WORLD";
/// The version the demo runs as, whatever the build's: baselines don't change with a release.
pub const VERSION: &str = "1.0.0";
/// The scheduler's pace: a test asks for a check and waits for it.
const TICK: Duration = Duration::from_millis(250);
/// How long before the window opens its world began: when the first check was made.
const EARLIER: SignedDuration = SignedDuration::from_hours(2);
/// Longest wait for what follows a check (nothing here waits on a network).
const LOOKUPS_WAIT: Duration = Duration::from_secs(30);
/// The data folder the Settings tab shows: the scratch folder's own name changes with every run, and its path is this
/// PC's.
pub const SHOWN_FOLDER: &str = r"D:\Bounty Board demo";

/// How a run's world differs from the usual one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Twist {
    /// The app isn't activated: it opens on the licence screen, and `bounty_board_licence::testing::KEY` activates
    /// it.
    Unlicensed,
    /// A newer version is out, and this copy can install it.
    NewVersion,
    /// A save to the credential store takes [`accounts::VAULT_PACE`].
    SlowVault,
}

impl Twist {
    const ALL: [(&'static str, Self); 3] = [
        ("unlicensed", Self::Unlicensed),
        ("new-version", Self::NewVersion),
        ("slow-vault", Self::SlowVault),
    ];

    /// The twists `names` asks for.
    pub fn parse(names: &str) -> Result<Vec<Self>, String> {
        let names = names.split(',').map(str::trim);
        let twists = names.filter(|name| !name.is_empty()).map(|name| {
            let known = Self::ALL.iter().find(|(known, _)| *known == name);
            known
                .map(|(_, twist)| *twist)
                .ok_or_else(|| format!("{TWISTS_ENV}: no twist is called {name}"))
        });
        twists.collect()
    }

    /// The twists this process was started with.
    pub fn asked_for() -> Result<Vec<Self>, String> {
        Self::parse(&std::env::var(TWISTS_ENV).unwrap_or_default())
    }
}

/// Why the demo could not be opened.
#[derive(Debug, thiserror::Error)]
pub enum DemoError {
    #[error(transparent)]
    Build(#[from] BuildError),
    #[error("the demo data: {0}")]
    Store(#[from] StoreError),
    #[error("the demo players: {0}")]
    Players(#[from] PlayerError),
    #[error("the demo's rule of automatic entries: {0}")]
    Rule(#[from] EntryError),
    #[error("the demo settings are locked")]
    Settings(#[from] SettingsLocked),
    #[error("the demo's check failed: {0}")]
    Check(String),
    #[error("what follows the demo's check is still running after {LOOKUPS_WAIT:?}")]
    Slow,
}

/// The world of one run.
struct Demo {
    clock: FakeClock,
    web: Web,
}

/// The app on the demo world kept in `folder`, filled when it is new.
pub fn open(folder: &DataFolder, twists: &[Twist]) -> Result<Services, DemoError> {
    let (demo, adapters) = Demo::make(folder, twists);
    let mut services = composition::build(folder, adapters)?;
    services.data_folder = PathBuf::from(SHOWN_FOLDER);
    services.log_folder = services.data_folder.join("logs");
    if services.board.last_run()?.is_none() {
        demo.fill(&services)?;
    }
    demo.clock.set(start());
    demo.web.more_is_listed();
    Ok(services)
}

impl Demo {
    /// The world and its stand-ins for everything outside `folder`.
    fn make(folder: &DataFolder, twists: &[Twist]) -> (Self, Adapters) {
        let outside = Arc::new(Outside::of(folder));
        let licence = LicenceWorld::new();
        licence.clock.set(start() - EARLIER); // before anything is signed: no clock may go back after
        if !twists.contains(&Twist::Unlicensed) {
            licence.licensed(); // as on every start after the first
        }
        let clock = licence.clock.clone();
        let web = Web::new(&outside, twists);
        let pictures = |name: &str| {
            let files = pictures::Drawn::in_folder(folder.root().join(name));
            Arc::new(Noted::new(&outside, "pictures", files))
        };
        let adapters = Adapters {
            sources: web.sources(),
            accounts: accounts::accounts(&outside, &licence, twists),
            channels: pc::channels(&outside),
            pictures: Pictures {
                prizes: pictures("prize_pictures"),
                products: pictures("product_pictures"),
                unsaved: Arc::new(Noted::new(&outside, "picture address", pictures::ReadDrawn)),
            },
            system: pc::system(&outside, folder, twists),
            clock: Arc::new(clock.clone()),
            licence_config: licence_config(),
            version: VERSION.to_owned(),
            tick: TICK,
        };
        (Self { clock, web }, adapters)
    }

    /// Something to show in every tab: two players, a first check some time ago, and one now that finds changes.
    fn fill(&self, services: &Services) -> Result<(), DemoError> {
        services.settings.update(&mut data::settings)?;
        data::add_players(&services.players)?;
        if !services.licence.status().licensed() {
            return Ok(()); // as on a first start: the activation starts the first check
        }
        check(services)?;
        self.clock.set(start());
        self.web.more_is_listed();
        check(services)?;
        data::add_plans(services)?;
        tracing::info!(target: "bounty_board::demo", "the demo world is filled");
        Ok(())
    }
}

/// A check, and everything it is followed by.
fn check(services: &Services) -> Result<(), DemoError> {
    services.scheduler.trigger_check(); // the second one isn't due yet
    services.scheduler.run_once()?;
    let outcome = services.board.last_run()?.and_then(|run| run.outcome);
    let outcome = outcome.unwrap_or_default();
    if !outcome.ok || !outcome.error.is_empty() {
        return Err(DemoError::Check(outcome.error));
    }
    if services.scheduler.wait_for_lookups(LOOKUPS_WAIT) {
        Ok(())
    } else {
        Err(DemoError::Slow)
    }
}
