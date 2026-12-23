/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:56.378994
+ Revised: 	2026/12/20 21:34:53.436073
*/

//! What the tab asks of the use cases.

use super::locked;
use crate::{Secret, SettingsData};
use bounty_board_alerts::NotifyError;
use bounty_board_check::diagnostics::DiagnosticsError;
use bounty_board_core::{geo::Coordinates, store::StoreError};
use bounty_board_settings::{
    HomeLocation, SettingsLocked, SettingsRepository, ports::SecretVaultError,
    testing::FakeSettings,
};
use bounty_board_stores::{HomeError, ports::GeocodeError};
use std::{
    collections::{BTreeMap, HashMap},
    io,
    path::Path,
    sync::{Arc, Condvar, Mutex, PoisonError},
    thread,
};

/// The store with the longest name, wider than the least window has room for.
pub const LONGEST: i64 = 32;

/// How a background answer comes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Answers {
    #[default]
    AtOnce,
    /// Not before they are let through.
    Held,
    /// The app itself fails.
    Panic,
}

/// Where one kind of answer waits while it is shut.
#[derive(Default)]
pub struct Gate {
    shut: Mutex<bool>,
    opened: Condvar,
    waiting: Mutex<usize>,
}

impl Gate {
    pub fn shut(&self) {
        *locked(&self.shut) = true;
    }

    pub fn open(&self) {
        *locked(&self.shut) = false;
        self.opened.notify_all();
    }

    /// How many answers are waiting.
    pub fn waiting(&self) -> usize {
        *locked(&self.waiting)
    }

    fn pass(&self) {
        *locked(&self.waiting) += 1;
        let passed = self.opened.wait_while(locked(&self.shut), |shut| *shut);
        drop(passed.unwrap_or_else(PoisonError::into_inner));
        *locked(&self.waiting) -= 1;
    }
}

/// What waits on something fails the test when it is asked on the window's thread.
pub struct FakeModel {
    settings: Arc<FakeSettings>,
    window: thread::ThreadId,
    answers: Mutex<Answers>,
    let_through: Condvar,
    pub places: Mutex<HashMap<String, (f64, f64)>>,
    /// The places looked up.
    pub asked: Mutex<Vec<String>>,
    /// The location service doesn't answer.
    pub unreachable: Mutex<bool>,
    secrets: Mutex<HashMap<Secret, String>>,
    pub vault_locked: Mutex<bool>,
    /// No secret can be saved, but they can be read.
    pub vault_read_only: Mutex<bool>,
    /// Where a secret waits before it is kept.
    pub saving: Gate,
    /// Where the token waits once it was read, or couldn't be, on its way back.
    pub token_read: Gate,
    pub chat: Mutex<Result<String, NotifyError>>,
    stores: BTreeMap<i64, String>,
    /// How often the stores' names were read.
    pub names_read: Mutex<usize>,
    /// The name of the thread of each piece of background work, in order.
    threads: Mutex<Vec<String>>,
    /// How often the store events were to be searched.
    pub searches: Mutex<usize>,
    /// Why the zip can't be written, as Windows would say it.
    pub zip_refused: Mutex<Option<io::ErrorKind>>,
}

impl FakeModel {
    pub fn new(settings: Arc<FakeSettings>) -> Self {
        let stores = [
            (7, "Hobby Port"),
            (30, "Dragon's Lair Cards & Games"),
            (31, ""),
            (
                LONGEST,
                "The Grand Line Trading Post: Collectible Card Games, Board Games, Miniatures and Tournament Centre of the North",
            ),
        ];
        Self {
            settings,
            window: thread::current().id(),
            answers: Mutex::default(),
            let_through: Condvar::new(),
            places: Mutex::default(),
            asked: Mutex::default(),
            unreachable: Mutex::default(),
            secrets: Mutex::default(),
            vault_locked: Mutex::default(),
            vault_read_only: Mutex::default(),
            saving: Gate::default(),
            token_read: Gate::default(),
            chat: Mutex::new(Ok("5".to_owned())),
            stores: stores.map(|(id, name)| (id, name.to_owned())).into(),
            names_read: Mutex::default(),
            threads: Mutex::default(),
            searches: Mutex::default(),
            zip_refused: Mutex::default(),
        }
    }

    pub fn answer(&self, how: Answers) {
        *locked(&self.answers) = how;
        self.let_through.notify_all();
    }

    /// Background work begins, and goes on when it may.
    fn works(&self) {
        let here = thread::current();
        assert_ne!(here.id(), self.window, "waited on the window's thread");
        locked(&self.threads).push(here.name().unwrap_or_default().to_owned());
        let held = self
            .let_through
            .wait_while(locked(&self.answers), |how| *how == Answers::Held);
        let how = *held.unwrap_or_else(PoisonError::into_inner);
        assert!(how != Answers::Panic, "boom");
    }

    pub fn place(&self, name: &str, at: (f64, f64)) {
        locked(&self.places).insert(name.to_owned(), at);
    }

    pub fn hold(&self, which: Secret, value: &str) {
        locked(&self.secrets).insert(which, value.to_owned());
    }

    pub fn held(&self, which: Secret) -> String {
        let secrets = locked(&self.secrets);
        secrets.get(&which).cloned().unwrap_or_default()
    }

    /// How many pieces of work the threads called `thread` did.
    pub fn runs_of(&self, thread: &str) -> usize {
        let threads = locked(&self.threads);
        threads.iter().filter(|name| *name == thread).count()
    }

    fn vault(&self) -> Result<(), SecretVaultError> {
        if *locked(&self.vault_locked) {
            return Err(SecretVaultError("locked".to_owned()));
        }
        Ok(())
    }
}

impl SettingsData for FakeModel {
    fn store_names(&self) -> Result<BTreeMap<i64, String>, StoreError> {
        self.works();
        *locked(&self.names_read) += 1;
        Ok(self.stores.clone())
    }

    fn set_home(&self, place: &str) -> Result<Option<Coordinates>, HomeError> {
        self.works();
        locked(&self.asked).push(place.to_owned());
        if *locked(&self.unreachable) {
            return Err(GeocodeError("timed out".to_owned()).into());
        }
        let Some((latitude, longitude)) = locked(&self.places).get(place).copied() else {
            return Ok(None);
        };
        self.settings.update(&mut |settings| {
            place.clone_into(&mut settings.home.label);
            settings.home.latitude = Some(latitude);
            settings.home.longitude = Some(longitude);
        })?;
        Ok(Some(Coordinates::new(latitude, longitude)))
    }

    fn secret(&self, which: Secret) -> Result<String, SecretVaultError> {
        self.works();
        let read = self.vault().map(|()| self.held(which));
        if which == Secret::TelegramToken {
            self.token_read.pass();
        }
        read
    }

    fn save_secret(&self, which: Secret, value: &str) -> Result<(), SecretVaultError> {
        self.works();
        self.saving.pass();
        self.vault()?;
        if *locked(&self.vault_read_only) {
            return Err(SecretVaultError("read only".to_owned()));
        }
        self.hold(which, value);
        Ok(())
    }

    fn find_telegram_chat(&self) -> Result<String, NotifyError> {
        self.works();
        locked(&self.chat).clone()
    }

    fn save_diagnostics(&self, target: &Path) -> Result<(), DiagnosticsError> {
        self.works();
        if let Some(refused) = *locked(&self.zip_refused) {
            return Err(io::Error::new(refused, "refused").into());
        }
        Ok(std::fs::write(target, b"PK")?)
    }

    fn clear_home(&self) -> Result<(), SettingsLocked> {
        let cleared = self
            .settings
            .update(&mut |settings| settings.home = HomeLocation::default());
        cleared.map(drop)
    }

    fn toggle_favourite(&self, store_id: i64) -> Result<bool, SettingsLocked> {
        let mut now = false;
        self.settings.update(&mut |settings| {
            let favourites = &mut settings.stores.favourite_stores;
            now = !favourites.contains(&store_id);
            if now {
                favourites.push(store_id);
            } else {
                favourites.retain(|id| *id != store_id);
            }
        })?;
        Ok(now)
    }

    fn search_stores(&self) {
        *locked(&self.searches) += 1;
    }
}
