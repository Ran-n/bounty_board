/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 03:11:15.156899
+ Revised: 	2026/12/22 03:11:15.156899
*/

//! The regression of a person's run on the user's own places: a run on a scratch PC writes nothing under the user's
//! AppUserModelIDs or start-at-logon entry, and names its own places in its log. The user's places are only read, before
//! and after, never written or deleted.

use crate::release::{only_the_network_failed, own_places_only};
use bounty_board::start::APP_ID_KEY;
use bounty_board_core::{APP_USER_MODEL_ID, TEST_APP_USER_MODEL_ID};
use bounty_board_ui_shared::harness::{App, Launch, scratch};
use bounty_board_windows::{
    ScratchPc,
    autostart::{RUN_KEY, VALUE_NAME},
    registry::{RegKey, Registry, WinRegistry, is_missing},
};
use std::io;

/// The places of the user's own account a person's run must never write, read before and after the run: every
/// AppUserModelID the user has (their names only), this app's id's `DisplayName`, and the start-at-logon entry.
#[derive(Debug, PartialEq)]
struct UsersPlaces {
    app_ids: Vec<String>,
    display_name: Option<String>,
    logon_entry: Option<String>,
}

impl UsersPlaces {
    fn read() -> Self {
        let registry = WinRegistry::new();
        Self {
            app_ids: missing_as_none(registry.subkeys(RegKey::user(APP_ID_KEY)))
                .unwrap_or_default(),
            display_name: missing_as_none(registry.read(
                RegKey::user(&format!(r"{APP_ID_KEY}\{APP_USER_MODEL_ID}")),
                "DisplayName",
            )),
            logon_entry: missing_as_none(registry.read(RegKey::user(RUN_KEY), VALUE_NAME)),
        }
    }
}

/// What a read found: `None` where Windows says it isn't there, any other error failing the test.
fn missing_as_none<T>(read: io::Result<T>) -> Option<T> {
    match read {
        Ok(found) => Some(found),
        Err(error) if is_missing(&error) => None,
        Err(error) => panic!("the user's registry can't be read: {error}"),
    }
}

#[test]
fn regression_a_persons_run_writes_nothing_under_the_users_own_keys() {
    let before = UsersPlaces::read();
    let pc = ScratchPc::new();
    let app = App::start_in(
        scratch(),
        Launch::person(env!("CARGO_BIN_EXE_bounty-board"), pc.run()).argument("--minimized"),
    );
    app.wait_for_log("Bounty Board started");
    let log = app.log();
    own_places_only(&log);
    assert!(
        log.contains(&format!(
            "credential service {}, app id {TEST_APP_USER_MODEL_ID}",
            pc.service()
        )),
        "the run names its own scratch PC's places: {log}"
    );
    only_the_network_failed(&app.errors(), &log);
    let scratch_registry = WinRegistry::scratch(&pc.registry_base());
    assert_eq!(
        scratch_registry
            .read(
                RegKey::user(&format!(r"{APP_ID_KEY}\{TEST_APP_USER_MODEL_ID}")),
                "DisplayName"
            )
            .expect("the id is registered on the scratch PC"),
        "Bounty Board"
    );
    app.close();
    assert_eq!(before, UsersPlaces::read(), "{log}");
}
