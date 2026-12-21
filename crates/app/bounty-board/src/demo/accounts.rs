/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:20.035073
+ Revised: 	2026/12/21 10:44:38.020292
*/

//! The made-up accounts: TCG+ and its sign-in window, the credential store and the licence server. Two players may
//! sign in, and Ana is. A token or a password is never written down.

use super::{
    Twist, data,
    outside::{Noted, Outside},
    web,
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

/// The accounts around `tcg_plus`, which the demo's running clock keeps in step ([`TcgPlus`]).
pub fn accounts(
    outside: &Arc<Outside>,
    licence: &LicenceWorld,
    twists: &[Twist],
    tcg_plus: TcgPlus,
) -> Accounts {
    let ports = licence.ports();
    let window = FakeSignInWindow::default();
    let vault = Vault {
        kept: data::vault(),
        pace: twists.contains(&Twist::SlowVault).then_some(VAULT_PACE),
    };
    Accounts {
        tcg_plus,
        sign_in: Arc::new(Noted::new(outside, "sign-in window", window)),
        vault: Arc::new(Noted::new(outside, "credential store", vault)),
        licence: LicencePorts {
            server: Arc::new(Noted::new(outside, "licence server", ports.server.clone())),
            ..ports
        },
    }
}

/// The made-up TCG+.
pub type TcgPlus = Arc<Noted<FakeTcgPlusApi>>;

/// TCG+ as a new world finds it: Ana's account and her entry.
pub fn tcg_plus(outside: &Arc<Outside>) -> TcgPlus {
    Arc::new(Noted::new(outside, "TCG+", data::tcg_plus()))
}

/// TCG+'s clock, as its answers' Date header tells it: `now` in whole seconds, as Python's desktop world did.
pub fn tell_the_time(tcg_plus: &TcgPlus, now: jiff::Timestamp) {
    let server = jiff::Timestamp::from_second(now.as_second()).unwrap_or(now);
    let clock = ServerClock {
        server,
        received: now,
    };
    tcg_plus.inner.with(|state| state.clock = Some(clock));
}

impl TcgPlusAccountApi for Noted<FakeTcgPlusApi> {
    fn renew(&self, token: &str) -> Result<String, SourceError> {
        self.note("a fresh session").renew(token)
    }

    fn account(&self, token: &str) -> Result<TcgPlusAccount, SourceError> {
        self.note("whose session it is").account(token)
    }

    /// In a world with `Twist::AutoEntry`, TCG+ says when [`web::OPENS_LATER`] opens for entries.
    fn conditions(&self, token: &str, event_id: i64) -> Result<EntryConditions, SourceError> {
        let mut conditions = self
            .note(json!({"conditions": event_id}))
            .conditions(token, event_id)?;
        if let Some(opens) = web::opening(self.folder()).filter(|_| event_id == web::OPENS_LATER) {
            conditions.opens_at = Some(opens);
        }
        Ok(conditions)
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
