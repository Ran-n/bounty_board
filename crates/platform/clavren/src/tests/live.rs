/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:44.700025
+ Revised: 	2026/12/15 15:55:33.481960
*/

//! Ported from `tests/adapters/test_live_clavren.py`: the contract with the real licence server
//! (clavren.breren.com). Ignored by default: the release gate runs them (`cargo test -- --ignored`) with a test
//! licence's key in `BOUNTY_BOARD_LICENCE_TEST_KEY`, through Tor or a proxy the user starts
//! (the proxy variables). The licence is kept in memory, never in the app's data folder; each run adds an
//! activation named `<computer> (live test)` to that licence.
//!
//! Without the key they fail, naming the variable: Python's fixture skips them, but libtest has no skip, and a
//! release gate that ran them without the key must not show them as passed.

use crate::crypto::Ed25519Crypto;
use crate::server::{HttpLicenceServer, LICENCE_SERVER};
use bounty_board_core::SystemClock;
use bounty_board_http::{Client, Route};
use bounty_board_licence::testing::{MemoryLicenceStore, licence_config};
use bounty_board_licence::{Licence, LicenceConfig, LicenceKind, LicencePorts};
use std::sync::Arc;

const KEY_ENV: &str = "BOUNTY_BOARD_LICENCE_TEST_KEY";

/// The test key; a failure naming the variable without it.
fn test_key() -> String {
    std::env::var(KEY_ENV)
        .ok()
        .filter(|key| !key.is_empty())
        .unwrap_or_else(|| panic!("not run: set {KEY_ENV} to a Bounty Board test licence's key"))
}

/// The licence on the real server, and the test key.
fn live_licence() -> (Licence, String) {
    let key = test_key();
    let computer = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "computer".to_owned());
    let config = LicenceConfig {
        device_name: format!("{computer} (live test)"),
        ..licence_config()
    };
    let http = Client::new(&Route::Environment).expect("a client");
    let ports = LicencePorts {
        store: Arc::new(MemoryLicenceStore::default()),
        server: Arc::new(HttpLicenceServer::new(http, LICENCE_SERVER).expect("HTTPS")),
        crypto: Arc::new(Ed25519Crypto::shipped().expect("the shipped keys")),
        clock: Arc::new(SystemClock),
    };
    (Licence::new(config, ports), key)
}

#[test]
#[ignore = "live: needs the network and a test licence key (release gate only)"]
fn test_a_test_key_activates_and_checks_against_the_real_server() {
    let (licence, key) = live_licence();
    let activated = licence.activate(&key).expect("saved");
    assert!(activated.licensed() && activated.test);
    let checked = licence.check().expect("decided");
    assert!(checked.licensed() && checked.offline_until >= activated.offline_until);
}

#[test]
#[ignore = "live: needs the network and a test licence key (release gate only)"]
fn test_an_unknown_key_is_refused_by_the_real_server() {
    let (licence, _) = live_licence();
    let refused = licence.activate("BRN-0000-0000-0000-0000").expect("saved");
    assert_eq!(refused.kind, LicenceKind::InvalidKey);
}
