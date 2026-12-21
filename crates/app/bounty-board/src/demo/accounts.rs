/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:20.035073
+ Revised: 	2026/12/20 22:50:24.771413
*/

//! The made-up accounts: TCG+ and its sign-in window, the credential store and the licence server. Two players may
//! sign in, and Ana is. A token or a password is never written down.

use super::{
    Twist, data,
    outside::{Noted, Outside},
};
use crate::composition::Accounts;
use bounty_board_core::failures::SourceError;
use bounty_board_entries::{
    Answer, Area, EntryConditions, EntryResult, ServerClock, SignInWindow, SignInWindowError,
    TcgPlusAccount, TcgPlusAccountApi,
    testing::{FakeSignInWindow, FakeTcgPlusApi},
};
use bounty_board_licence::{
    LicencePorts, LicenceServer, ServerAnswer, ServerUnreachable, testing::LicenceWorld,
};
use bounty_board_settings::{SecretVault, SecretVaultError, testing::FakeVault};
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::Arc, time::Duration};

/// How long a save to the credential store takes in a world with [`Twist::SlowVault`].
pub const VAULT_PACE: Duration = Duration::from_secs(2);

pub fn accounts(outside: &Arc<Outside>, licence: &LicenceWorld, twists: &[Twist]) -> Accounts {
    let ports = licence.ports();
    let window = FakeSignInWindow::default();
    let vault = Vault {
        kept: data::vault(),
        pace: twists.contains(&Twist::SlowVault).then_some(VAULT_PACE),
    };
    Accounts {
        tcg_plus: Arc::new(Noted::new(outside, "TCG+", data::tcg_plus())),
        sign_in: Arc::new(Noted::new(outside, "sign-in window", window)),
        vault: Arc::new(Noted::new(outside, "credential store", vault)),
        licence: LicencePorts {
            server: Arc::new(Noted::new(outside, "licence server", ports.server.clone())),
            ..ports
        },
    }
}

impl TcgPlusAccountApi for Noted<FakeTcgPlusApi> {
    fn renew(&self, token: &str) -> Result<String, SourceError> {
        self.note("a fresh session").renew(token)
    }

    fn account(&self, token: &str) -> Result<TcgPlusAccount, SourceError> {
        self.note("whose session it is").account(token)
    }

    fn conditions(&self, token: &str, event_id: i64) -> Result<EntryConditions, SourceError> {
        self.note(json!({"conditions": event_id}))
            .conditions(token, event_id)
    }

    fn register(
        &self,
        token: &str,
        event_id: i64,
        answers: &[Answer],
    ) -> Result<EntryResult, SourceError> {
        self.note(json!({"enter": event_id, "answers": answers.len()}))
            .register(token, event_id, answers)
    }

    fn cancel(&self, token: &str, event_id: i64) -> Result<EntryResult, SourceError> {
        self.note(json!({"cancel": event_id}))
            .cancel(token, event_id)
    }

    fn entered(&self, token: &str) -> Result<BTreeSet<i64>, SourceError> {
        self.note("the entered events").entered(token)
    }

    fn server_clock(&self) -> Option<ServerClock> {
        self.inner.server_clock()
    }
}

impl SignInWindow for Noted<FakeSignInWindow> {
    fn capture(&self, over: Option<Area>) -> Result<Option<String>, SignInWindowError> {
        self.note("sign in").capture(over)
    }

    fn visit(
        &self,
        token: &str,
        url: &str,
        over: Option<Area>,
    ) -> Result<Option<String>, SignInWindowError> {
        self.note(url).visit(token, url, over)
    }

    fn close(&self) {
        self.inner.close();
    }
}

/// The credential store, in memory; a save takes its time when the world asks for it.
pub struct Vault {
    kept: FakeVault,
    pace: Option<Duration>,
}

impl SecretVault for Noted<Vault> {
    fn get(&self, name: &str) -> Result<String, SecretVaultError> {
        self.note(json!({"read": name})).kept.get(name)
    }

    /// Written down when asked, and again once it is kept.
    fn set(&self, name: &str, value: &str) -> Result<(), SecretVaultError> {
        let vault = self.note(json!({"write": name}));
        if let Some(pace) = vault.pace {
            std::thread::sleep(pace);
        }
        vault.kept.set(name, value)?;
        self.note(json!({"written": name}));
        Ok(())
    }
}

impl LicenceServer for Noted<Arc<dyn LicenceServer>> {
    fn post(&self, path: &str, body: &Value) -> Result<ServerAnswer, ServerUnreachable> {
        self.note(path).post(path, body)
    }
}
