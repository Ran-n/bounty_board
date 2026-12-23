/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 16:16:02.238373
+ Revised: 	2026/12/22 20:18:06.207846
*/

//! The states the tab is found in.

use crate::{
    Secret,
    tests::made_up::{Answers, LONGEST, NEW, RUNNING, World, locked},
};
use bounty_board_core::{Clock, SourceError};
use bounty_board_licence::testing::{CANONICAL, FakeLicenceRecord, KEY};
use bounty_board_settings::LoadProblem;
use bounty_board_ui_shared::harness::{App as Harness, Launch};
use bounty_board_update::{
    InstallPhase, UpdateError, UpdateProblem,
    testing::{Files, Gate, Outcome, release, release_with},
};
use jiff::ToSpan;
use std::sync::Mutex;

const STATE_ENV: &str = "BOUNTY_BOARD_TEST_SETTINGS";

/// What the tab is found in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// The app's first start, with its licence.
    New,
    /// Long used: a home, favourites, channels and browsers.
    Used,
    /// The same, following one store more, with the longest name.
    Followed,
    /// The settings file was locked at start-up, so nothing can be saved.
    Locked,
    /// Nothing holds: the settings were reset, the licence is to be confirmed, the credential store is locked, the
    /// browser is gone and the log level is set outside.
    Wrong,
    /// The credential store, Telegram and the location service hold their answers back.
    Held,
    /// No location service, and no new version. The licence is a test one whose days without internet run out.
    Offline,
    /// The site of the new versions holds its answer back.
    Checking,
    /// A new version without a build the app can trust.
    NoBuild,
    /// A new version, in an app that can install it.
    Out,
    /// The same, skipped.
    Skipped,
    /// The same, Windows not saying yet whether the app's folder can be written.
    Preparing,
    /// The same, half downloaded.
    Downloading,
    /// The same, downloaded.
    Ready,
    /// The same, its download damaged.
    Failed,
    /// A build from source, which a new version is never installed in.
    FromSource,
    /// Opened from the licence screen of a copy never activated, a new version out.
    OnLicenceScreen,
}

impl Found {
    const ALL: [Self; 17] = [
        Self::New,
        Self::Used,
        Self::Followed,
        Self::Locked,
        Self::Wrong,
        Self::Held,
        Self::Offline,
        Self::Checking,
        Self::NoBuild,
        Self::Out,
        Self::Skipped,
        Self::Preparing,
        Self::Downloading,
        Self::Ready,
        Self::Failed,
        Self::FromSource,
        Self::OnLicenceScreen,
    ];

    pub(super) fn asked_for() -> Self {
        let name = std::env::var(STATE_ENV).expect("the state the tab is found in");
        let mut all = Self::ALL.into_iter();
        all.find(|found| format!("{found:?}") == name)
            .expect("a state by that name")
    }

    /// The tab in this state, in a window of its own, once what it reads is read.
    #[must_use]
    pub fn open(self) -> Harness {
        let launch = Launch::page("tests::pages::the_page");
        let app = Harness::drawn(launch.environment(STATE_ENV, format!("{self:?}")));
        if self != Self::Held {
            app.wait_for("what it reads", |state| {
                let page = state.page();
                page["system"]["read"] == true
                    && page["channels"]["secrets"][1]["read"] == true
                    && page["favourites"][0] != "Store 7"
            });
        }
        app
    }

    pub(super) fn world(self) -> World {
        let mut world = World::new();
        if !matches!(self, Self::Wrong | Self::Offline | Self::OnLicenceScreen) {
            world.licence.activate(KEY).expect("activates");
        }
        match self {
            Self::New => {}
            Self::Used => use_it(&world),
            Self::Followed => {
                use_it(&world);
                world.change(|settings| settings.stores.favourite_stores.push(LONGEST));
            }
            Self::Locked => {
                world.model.place("Vigo, Spain", (42.24, -8.72));
                world.refuse_saves();
            }
            Self::Wrong => break_it(&mut world),
            Self::FromSource => {
                world = world.built_from_source();
                world.updates.check();
            }
            Self::Held => world.model.answer(Answers::Held),
            Self::Offline => go_offline(&world),
            Self::Checking => never_answered(&world.feed.result),
            Self::NoBuild => {
                let unsigned = release_with(NEW, Files::Unsigned);
                world.feed.set(Ok(unsigned));
                world.updates.check();
            }
            Self::Out
            | Self::OnLicenceScreen
            | Self::Skipped
            | Self::Preparing
            | Self::Downloading
            | Self::Ready
            | Self::Failed => {
                world.updates.check();
                self.update(&world);
            }
        }
        world
    }

    /// How far the new version is.
    fn update(self, world: &World) {
        let offered = world.updates.status().offered.expect("a new version");
        match self {
            Self::Skipped => world.change(|settings| NEW.clone_into(&mut settings.updates.skipped)),
            Self::Preparing => {
                never_answered(&world.installer.writable);
                world.installs.install(&offered);
                while world.installs.state().phase != InstallPhase::CheckingFolder {
                    std::thread::yield_now();
                }
            }
            Self::Downloading => {
                *locked(&world.downloader.steps) = vec![400];
                *locked(&world.downloader.hold) = Some(Gate::default());
                world.installs.install(&offered);
                while world.installs.state().percent() != Some(40) {
                    std::thread::yield_now();
                }
            }
            Self::Ready => drop(world.installs.prepare(&offered)),
            Self::Failed => {
                let damaged = UpdateError::new(UpdateProblem::Damaged, "checksum mismatch");
                world.downloader.set_outcome(Outcome::Fail(damaged));
                world.installs.prepare(&offered);
            }
            _ => {}
        }
    }
}

/// Whoever reads `what` waits until the window's process ends.
fn never_answered<T>(what: &Mutex<T>) {
    std::mem::forget(locked(what));
}

fn use_it(world: &World) {
    world.install_browsers();
    world.model.place("Vigo, Spain", (42.24, -8.72));
    world.model.hold(Secret::SmtpPassword, "a password");
    world.model.hold(Secret::TelegramToken, "123:abc");
    *locked(&world.model.chat) = Ok("4242".to_owned());
    world.change(|settings| {
        "Porto, Portugal".clone_into(&mut settings.home.label);
        settings.home.latitude = Some(41.1579);
        settings.home.longitude = Some(-8.6291);
        settings.event_keywords = vec!["treasure".to_owned(), "regional".to_owned()];
        settings.stores.favourite_stores = vec![7, 30, 31];
        settings.email.enabled = true;
        "ana@example.test".clone_into(&mut settings.email.sender);
        "ana@example.test".clone_into(&mut settings.email.recipient);
        "Brave".clone_into(&mut settings.browser);
        settings.close_to_tray = true;
    });
}

fn break_it(world: &mut World) {
    world.licence.activate(KEY).expect("activates");
    world.clock.advance((31 * 24).hours());
    world.install_browsers();
    world.change(|settings| "Opera".clone_into(&mut settings.browser));
    *locked(&world.model.vault_locked) = true;
    let backup = "settings.json.bad-2026-10-04".to_owned();
    *locked(&world.settings.problem) = Some(LoadProblem::Reset { backup });
    world.log_level = Some("WARNING".to_owned());
    world
        .feed
        .set(Err(SourceError::Unreachable("down".to_owned())));
    world.updates.check();
}

fn go_offline(world: &World) {
    let record = FakeLicenceRecord {
        test: true,
        expires_at: Some(world.clock.now() + (60 * 24).hours()),
        ..FakeLicenceRecord::default()
    };
    world.licences.server.set_licence(CANONICAL, record);
    world.licence.activate(KEY).expect("activates");
    world.clock.advance((26 * 24).hours());
    world.licences.server.go_down();
    *locked(&world.model.unreachable) = true;
    world.feed.set(Ok(release(RUNNING)));
    world.updates.check();
}
