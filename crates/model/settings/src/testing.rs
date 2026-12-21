/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:04.401974
+ Revised: 	2026/12/20 16:16:04.177459
*/

//! In-memory fakes of this crate's ports (`tests/fakes.py`'s part for the settings), for the tests of this crate
//! and the crates above it (feature `test-support`).

use crate::format;
use crate::listeners::Audience;
use crate::ports::{
    Autostart, BrowserCatalog, BrowserLaunchError, FolderOpener, InstalledBrowser, SecretVault,
    SecretVaultError,
};
use crate::preferences::Settings;
use crate::repository::{
    FailureListener, Listener, LoadProblem, SettingsLocked, SettingsRepository,
};
use crate::writer::SaveError;
use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Settings in memory: changes apply at once and listeners hear them; nothing is written anywhere.
pub struct FakeSettings {
    settings: Mutex<Arc<Settings>>,
    pub problem: Mutex<Option<LoadProblem>>,
    pub closed: AtomicBool,
    updating: Mutex<()>,
    listeners: Audience<Settings>,
    failure_listeners: Audience<SaveError>,
}

impl FakeSettings {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings: Mutex::new(Arc::new(settings)),
            problem: Mutex::new(None),
            closed: AtomicBool::new(false),
            updating: Mutex::new(()),
            listeners: Audience::new("a settings listener"),
            failure_listeners: Audience::new("a settings write-failure listener"),
        }
    }

    /// Pretends the file write of the latest change failed (what the real writer reports on its thread).
    pub fn fail_write(&self, error: &SaveError) {
        self.failure_listeners.tell(error);
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Relaxed)
    }
}

impl Default for FakeSettings {
    /// The fakes' settings: the defaults with Windows notifications off.
    fn default() -> Self {
        Self::new(Settings {
            toast_enabled: false,
            ..Settings::default()
        })
    }
}

impl SettingsRepository for FakeSettings {
    fn current(&self) -> Arc<Settings> {
        Arc::clone(&locked(&self.settings))
    }

    fn load_problem(&self) -> Option<LoadProblem> {
        locked(&self.problem).clone()
    }

    fn update(
        &self,
        change: &mut dyn FnMut(&mut Settings),
    ) -> Result<Arc<Settings>, SettingsLocked> {
        if *locked(&self.problem) == Some(LoadProblem::Locked) {
            return Err(SettingsLocked);
        }
        let updated = {
            let _one_at_a_time = locked(&self.updating);
            let mut updated = format::copied(&self.current());
            change(&mut updated);
            let updated = Arc::new(updated);
            *locked(&self.settings) = Arc::clone(&updated);
            updated
        };
        self.listeners.tell(&updated);
        Ok(updated)
    }

    fn subscribe(&self, listener: Listener) {
        self.listeners.add(listener);
    }

    fn subscribe_write_failed(&self, listener: FailureListener) {
        self.failure_listeners.add(listener);
    }

    fn close(&self) {
        self.closed.store(true, Ordering::Relaxed);
    }
}

/// Installed browsers kept in a list; launches are recorded, or fail with `error`.
#[derive(Default)]
pub struct FakeBrowserCatalog {
    pub browsers: Mutex<Vec<InstalledBrowser>>,
    pub launched: Mutex<Vec<(String, String)>>,
    pub error: Mutex<Option<BrowserLaunchError>>,
}

impl FakeBrowserCatalog {
    pub fn new(browsers: Vec<InstalledBrowser>) -> Self {
        Self {
            browsers: Mutex::new(browsers),
            ..Self::default()
        }
    }

    pub fn launches(&self) -> Vec<(String, String)> {
        locked(&self.launched).clone()
    }

    pub fn fail_with(&self, error: BrowserLaunchError) {
        *locked(&self.error) = Some(error);
    }
}

impl BrowserCatalog for FakeBrowserCatalog {
    fn installed(&self) -> Vec<InstalledBrowser> {
        locked(&self.browsers).clone()
    }

    fn launch(&self, browser: &InstalledBrowser, url: &str) -> Result<(), BrowserLaunchError> {
        if let Some(error) = locked(&self.error).clone() {
            return Err(error);
        }
        locked(&self.launched).push((browser.key.clone(), url.to_owned()));
        Ok(())
    }
}

/// The start-at-logon entry as a switch; `fail` makes every call fail as Windows would.
#[derive(Default)]
pub struct FakeAutostart {
    pub enabled: AtomicBool,
    pub fail: AtomicBool,
}

impl FakeAutostart {
    fn check(&self) -> io::Result<()> {
        if self.fail.load(Ordering::Relaxed) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "registry refused",
            ));
        }
        Ok(())
    }
}

impl Autostart for FakeAutostart {
    fn is_enabled(&self) -> io::Result<bool> {
        self.check()?;
        Ok(self.enabled.load(Ordering::Relaxed))
    }

    fn enable(&self) -> io::Result<()> {
        self.check()?;
        self.enabled.store(true, Ordering::Relaxed);
        Ok(())
    }

    fn disable(&self) -> io::Result<()> {
        self.check()?;
        self.enabled.store(false, Ordering::Relaxed);
        Ok(())
    }
}

/// Secrets in a map; `fail` makes every call fail as a locked credential store would.
#[derive(Default)]
pub struct FakeVault {
    pub secrets: Mutex<BTreeMap<String, String>>,
    pub fail: AtomicBool,
}

impl SecretVault for FakeVault {
    fn get(&self, name: &str) -> Result<String, SecretVaultError> {
        if self.fail.load(Ordering::Relaxed) {
            return Err(SecretVaultError(format!(
                "reading {name}: the vault is locked"
            )));
        }
        Ok(locked(&self.secrets).get(name).cloned().unwrap_or_default())
    }

    fn set(&self, name: &str, value: &str) -> Result<(), SecretVaultError> {
        if self.fail.load(Ordering::Relaxed) {
            return Err(SecretVaultError(format!(
                "writing {name}: the vault is locked"
            )));
        }
        let mut secrets = locked(&self.secrets);
        if value.is_empty() {
            secrets.remove(name);
        } else {
            secrets.insert(name.to_owned(), value.to_owned());
        }
        Ok(())
    }
}

/// The folders shown, kept in a list instead; `fail` makes every one fail as a missing Explorer would.
#[derive(Default)]
pub struct FakeFolders {
    pub fail: AtomicBool,
    opened: Mutex<Vec<PathBuf>>,
}

impl FakeFolders {
    pub fn opened(&self) -> Vec<PathBuf> {
        locked(&self.opened).clone()
    }
}

impl FolderOpener for FakeFolders {
    fn open(&self, folder: &Path) -> io::Result<()> {
        if self.fail.load(Ordering::Relaxed) {
            return Err(io::Error::other("no explorer"));
        }
        locked(&self.opened).push(folder.to_owned());
        Ok(())
    }
}
