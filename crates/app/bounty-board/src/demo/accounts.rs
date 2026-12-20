/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:20.035073
+ Revised: 	2026/12/20 11:52:09.961712
*/

//! The made-up accounts: TCG+ and its sign-in window, the credential store and the licence server. Two players may
//! sign in, and Ana is. A token or a password is never written down.

use super::{
    data,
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
use std::{collections::BTreeSet, sync::Arc};

pub fn accounts(outside: &Arc<Outside>, licence: &LicenceWorld) -> Accounts {
    let ports = licence.ports();
    let window = FakeSignInWindow::default();
    Accounts {
        tcg_plus: Arc::new(Noted::new(outside, "TCG+", data::tcg_plus())),
        sign_in: Arc::new(Noted::new(outside, "sign-in window", window)),
        vault: Arc::new(Noted::new(outside, "credential store", data::vault())),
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

impl SecretVault for Noted<FakeVault> {
    fn get(&self, name: &str) -> Result<String, SecretVaultError> {
        self.note(json!({"read": name})).get(name)
    }

    fn set(&self, name: &str, value: &str) -> Result<(), SecretVaultError> {
        self.note(json!({"write": name})).set(name, value)
    }
}

impl LicenceServer for Noted<Arc<dyn LicenceServer>> {
    fn post(&self, path: &str, body: &Value) -> Result<ServerAnswer, ServerUnreachable> {
        self.note(path).post(path, body)
    }
}
