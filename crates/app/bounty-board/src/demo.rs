/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:19.984379
+ Revised: 	2026/12/27 12:16:06.555179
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
pub mod data;
pub mod outside;
pub mod pc;
mod pictures;
pub mod real_tiles;
pub mod release;
pub mod revoking;
pub mod saves;
#[cfg(test)]
mod tests;
pub mod web;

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
use jiff::{SignedDuration, ToSpan};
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
    /// The real tray icon in the notification area, which the tests post their clicks to, instead of none.
    Tray,
    /// Run from source (no app folder): nothing tells of new versions, and Settings says to update with git.
    FromSource,
    /// With [`Twist::NewVersion`]: the new version's release has no signature yet.
    Unsigned,
    /// With [`Twist::NewVersion`]: its build isn't what its `.b3` and signature say.
    DamagedDownload,
    /// With [`Twist::NewVersion`]: it is out only once [`web::OUT_LATER`] is in the data folder.
    VersionLater,
    /// Saves of the settings fail once [`saves::REFUSE_SAVES`] is in the data folder.
    RefusedSaves,
    /// A shutdown step of its own fails, before the others run.
    BrokenStep,
    /// The clock runs, and Dragon Cards' event ([`web::OPENS_LATER`]) opens for entries [`ENTRIES_OPEN_AFTER`] into
    /// each run.
    AutoEntry,
    /// The window opens only once a quit has been asked for ([`late_window`]): the tray's Quit comes first, every time.
    LateWindow,
    /// A first start on nothing: the site and the shops list nothing, and no player is added ([`web::Web::new`]).
    Empty,
    /// The licence server revokes the licence once [`revoking::REVOKE`] is in the data folder, and the daily check,
    /// a day later, finds it so.
    RevokedLater,
    /// The map draws Esri's real tiles, through the proxy the environment names ([`real_tiles`]); refused without one.
    /// Only for the README's Map picture: every other run keeps the made-up tiles and never reaches the web.
    RealTiles,
}

/// How long into a run of a world with [`Twist::AutoEntry`] Dragon Cards' event opens for entries.
pub const ENTRIES_OPEN_AFTER: Duration = Duration::from_secs(40);
/// Longest wait of [`Twist::LateWindow`] for the test.
const TEST_WAIT: Duration = Duration::from_secs(60);

impl Twist {
    const ALL: [(&'static str, Self); 15] = [
        ("unlicensed", Self::Unlicensed),
        ("new-version", Self::NewVersion),
        ("slow-vault", Self::SlowVault),
        ("tray", Self::Tray),
        ("from-source", Self::FromSource),
        ("unsigned", Self::Unsigned),
        ("damaged-download", Self::DamagedDownload),
        ("version-later", Self::VersionLater),
        ("refused-saves", Self::RefusedSaves),
        ("broken-step", Self::BrokenStep),
        ("auto-entry", Self::AutoEntry),
        ("late-window", Self::LateWindow),
        ("empty", Self::Empty),
        ("revoked-later", Self::RevokedLater),
        ("real-tiles", Self::RealTiles),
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
    #[error(transparent)]
    RealTiles(#[from] real_tiles::RealTilesError),
}

/// The world of one run.
struct Demo {
    clock: FakeClock,
    licence_server: Arc<bounty_board_licence::testing::FakeClavren>,
    web: Web,
    tcg_plus: accounts::TcgPlus,
}

/// The app on the demo world kept in `folder`, filled when it is new.
pub fn open(folder: &DataFolder, twists: &[Twist]) -> Result<Services, DemoError> {
    let (demo, mut adapters) = Demo::make(folder, twists);
    if twists.contains(&Twist::RealTiles) {
        let tiles = real_tiles::real_tiles(folder, |name| std::env::var(name).ok())?;
        adapters.sources.tiles = Arc::new(tiles);
    }
    let mut services = composition::build(folder, adapters)?;
    services.settings = saves::failing(services.settings, folder.root().to_path_buf(), twists);
    services.data_folder = PathBuf::from(SHOWN_FOLDER);
    services.log_folder = services.data_folder.join("logs");
    if services.board.last_run()?.is_none() {
        demo.fill(&services)?;
    }
    demo.clock.set(start());
    demo.web.more_is_listed();
    if services.update_watch.is_some() {
        services.updates.check_if_due(); // made before the window: what it finds is there from the first frame
    }
    if twists.contains(&Twist::VersionLater) {
        an_hour_later_once_out(&demo.clock, folder.root().join(web::OUT_LATER));
    }
    if twists.contains(&Twist::AutoEntry) {
        running(&demo.clock, &demo.tcg_plus);
    }
    if twists.contains(&Twist::RevokedLater) {
        services.licence_checks = revoking::checks(&services.licence);
        let world = (demo.licence_server.clone(), demo.clock.clone());
        revoking::once_asked(folder.root().join(revoking::REVOKE), world);
    }
    Ok(services)
}

/// With [`Twist::LateWindow`], wait until a quit is asked for before the window opens; at most [`TEST_WAIT`].
pub fn late_window(twists: &[Twist], quits: &async_channel::Receiver<&'static str>) {
    if !twists.contains(&Twist::LateWindow) {
        return;
    }
    tracing::info!(target: "bounty_board::demo", "the window opens once a quit is asked for");
    let asked = waited(|| !quits.is_empty());
    if !asked {
        tracing::warn!(target: "bounty_board::demo", "no quit asked for in {TEST_WAIT:?}: the window opens");
    }
}

/// Whether `done` came true within [`TEST_WAIT`].
fn waited(done: impl Fn() -> bool) -> bool {
    let deadline = std::time::Instant::now() + TEST_WAIT;
    while !done() {
        if std::time::Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

/// The clock goes on from the window's start, as a real one would; TCG+'s with it. TCG+ is told the time before
/// the thread starts: an opening a few seconds after the start is warmed up at once, and a warm-up that came before
/// the thread's first tick found no clock and warned.
fn running(clock: &FakeClock, tcg_plus: &accounts::TcgPlus) {
    accounts::tell_the_time(tcg_plus, start());
    let (clock, tcg_plus) = (clock.clone(), tcg_plus.clone());
    let began = std::time::Instant::now();
    let ticking = std::thread::Builder::new()
        .name("bounty-board-demo-clock".to_owned())
        .spawn(move || {
            loop {
                let elapsed =
                    SignedDuration::try_from(began.elapsed()).unwrap_or(SignedDuration::MAX);
                clock.set(start() + elapsed);
                accounts::tell_the_time(&tcg_plus, start() + elapsed);
                std::thread::sleep(Duration::from_millis(50));
            }
        });
    if let Err(error) = ticking {
        tracing::error!(target: "bounty_board::demo", "the demo's clock can't run: {error}");
    }
}

/// Once the new version is out, the clock moves an hour on, so the automatic checks look for it again.
fn an_hour_later_once_out(clock: &FakeClock, out: PathBuf) {
    let clock = clock.clone();
    let watching = std::thread::Builder::new()
        .name("bounty-board-demo-clock".to_owned())
        .spawn(move || {
            while !out.exists() {
                std::thread::sleep(Duration::from_millis(100));
            }
            clock.advance(1.hour());
            tracing::info!(target: "bounty_board::demo", "the new version is out; an hour has gone by");
        });
    if let Err(error) = watching {
        tracing::error!(target: "bounty_board::demo", "the demo's clock can't wait for the new version: {error}");
    }
}

/// The licence server and its clock, which the whole world keeps; the app is licensed unless `twists` say otherwise.
fn licence_world(twists: &[Twist]) -> LicenceWorld {
    let licence = LicenceWorld::new();
    licence.clock.set(start() - EARLIER); // before anything is signed: no clock may go back after
    if !twists.contains(&Twist::Unlicensed) {
        licence.licensed(); // as on every start after the first
    }
    licence
}

impl Demo {
    /// The world and its stand-ins for everything outside `folder`.
    fn make(folder: &DataFolder, twists: &[Twist]) -> (Self, Adapters) {
        let outside = Arc::new(Outside::of(folder));
        let licence = licence_world(twists);
        let clock = licence.clock.clone();
        let web = Web::new(&outside, folder, twists);
        let tcg_plus = accounts::tcg_plus(&outside);
        if twists.contains(&Twist::AutoEntry) {
            let after =
                SignedDuration::try_from(ENTRIES_OPEN_AFTER).unwrap_or(SignedDuration::ZERO);
            web::open_entries_at(folder, start() + after);
        }
        let pictures = |name: &str| {
            let files = pictures::Drawn::in_folder(folder.root().join(name));
            Arc::new(Noted::new(&outside, "pictures", files))
        };
        let adapters = Adapters {
            sources: web.sources(),
            accounts: accounts::accounts(&outside, &licence, twists, tcg_plus.clone()),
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
            system_language: None,
            halts: Vec::new(),
        };
        (
            Self {
                clock,
                licence_server: licence.server.clone(),
                web,
                tcg_plus,
            },
            adapters,
        )
    }

    /// Something to show in every tab: two players, a first check some time ago, and one now that finds changes.
    fn fill(&self, services: &Services) -> Result<(), DemoError> {
        services.settings.update(&mut data::settings)?;
        if self.web.is_empty() {
            return Ok(()); // a first start on nothing: the scheduler's first check finds nothing either
        }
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
