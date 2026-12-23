/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:42.400722
+ Revised: 	2026/12/15 15:10:42.400722
*/

//! A Clavren server in memory, signing real Ed25519 tokens, and a licence wired to it (`tests/licence_fakes.py`):
//! what the licence's tests, and the window's and the check's above it, run against (feature `test-support`).

mod clavren;
mod crypto;

pub use clavren::{FakeClavren, FakeLicenceRecord};
pub use crypto::{TestCrypto, fresh_seed};

use crate::licence::{CHECK_INTERVAL, Licence, LicenceConfig, LicencePorts};
use crate::ports::{LicenceStore, LicenceStoreError};
use bounty_board_core::testing::{FakeClock, start};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The product code the fakes use.
pub const PRODUCT: &str = "bounty-board";
/// Clavren's test vector key, as it is printed.
pub const KEY: &str = "BRN-79YN-44XQ-W025-377Z";
/// [`KEY`] in its canonical form.
pub const CANONICAL: &str = "BRN79YN44XQW025377Z";
/// A well-formed key the fake server doesn't know.
pub const OTHER_KEY: &str = "BRN-2222-3333-4444-5555";
/// How long the fake's tokens last.
pub const TOKEN_DAYS: i64 = 30;

pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the memory store holds and how it fails.
#[derive(Default)]
struct Saved {
    data: Option<Vec<u8>>,
    saves: usize,
    fail_saves: bool,
    fail_load: Option<LicenceStoreError>,
}

/// The saved state in memory; it can be told to fail its saves or its load.
#[derive(Default)]
pub struct MemoryLicenceStore(Mutex<Saved>);

impl MemoryLicenceStore {
    pub fn with_data(data: &[u8]) -> Self {
        let store = Self::default();
        store.set_data(data);
        store
    }

    pub fn data(&self) -> Option<Vec<u8>> {
        locked(&self.0).data.clone()
    }

    pub fn set_data(&self, data: &[u8]) {
        locked(&self.0).data = Some(data.to_vec());
    }

    /// How many saves succeeded.
    pub fn saves(&self) -> usize {
        locked(&self.0).saves
    }

    /// Every save fails from now on ("disk full").
    pub fn fail_saves(&self) {
        locked(&self.0).fail_saves = true;
    }

    pub fn allow_saves(&self) {
        locked(&self.0).fail_saves = false;
    }

    /// Loading fails with `error` (`None`: loads again).
    pub fn fail_load(&self, error: Option<LicenceStoreError>) {
        locked(&self.0).fail_load = error;
    }
}

impl LicenceStore for MemoryLicenceStore {
    fn load(&self) -> Result<Option<Vec<u8>>, LicenceStoreError> {
        let saved = locked(&self.0);
        saved
            .fail_load
            .clone()
            .map_or_else(|| Ok(saved.data.clone()), Err)
    }

    fn save(&self, data: &[u8]) -> Result<(), LicenceStoreError> {
        let mut saved = locked(&self.0);
        if saved.fail_saves {
            return Err(LicenceStoreError::Failed("disk full".to_owned()));
        }
        saved.data = Some(data.to_vec());
        saved.saves += 1;
        Ok(())
    }
}

/// The app as the fakes describe it.
pub fn licence_config() -> LicenceConfig {
    LicenceConfig {
        product: PRODUCT.to_owned(),
        app_version: "0.0.0-test".to_owned(),
        device_name: "TEST-PC".to_owned(),
        platform: "windows-x86_64".to_owned(),
        check_interval: CHECK_INTERVAL,
    }
}

/// A clock, a fake Clavren and a memory store, and licences on them.
#[derive(Clone)]
pub struct LicenceWorld {
    pub clock: FakeClock,
    pub server: Arc<FakeClavren>,
    pub store: Arc<MemoryLicenceStore>,
}

impl Default for LicenceWorld {
    fn default() -> Self {
        Self::new()
    }
}

impl LicenceWorld {
    /// A world at [`start`].
    pub fn new() -> Self {
        let clock = FakeClock::new(start());
        let server = Arc::new(FakeClavren::new(Arc::new(clock.clone())));
        Self {
            clock,
            server,
            store: Arc::default(),
        }
    }

    /// The same clock and server with a store of its own (another computer).
    pub fn with_store(&self, store: Arc<MemoryLicenceStore>) -> Self {
        Self {
            store,
            ..self.clone()
        }
    }

    /// The licence as the app starts it: everything comes from the saved state.
    pub fn licence(&self) -> Licence {
        self.licence_with(licence_config())
    }

    pub fn licence_with(&self, config: LicenceConfig) -> Licence {
        Licence::new(config, self.ports())
    }

    pub fn ports(&self) -> LicencePorts {
        LicencePorts {
            store: self.store.clone(),
            server: self.server.clone(),
            crypto: Arc::new(self.server.crypto()),
            clock: Arc::new(self.clock.clone()),
        }
    }

    /// A licence already activated on this computer, as on every start after the first.
    pub fn licensed(&self) -> Licence {
        let licence = self.licence();
        let status = licence
            .activate(KEY)
            .unwrap_or_else(|error| panic!("activating the fake licence: {error}"));
        assert!(status.licensed(), "the fake licence activates: {status:?}");
        licence
    }
}
