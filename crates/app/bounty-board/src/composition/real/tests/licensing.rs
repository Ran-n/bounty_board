/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 15:29:41.252482
+ Revised: 	2026/12/22 02:00:43.656387
*/

//! The real composition's licence: Clavren's, for this computer, kept in the data folder, checked by the scheduler's
//! side and by its own checks.

use super::{Built, DEAD, built_on, nowhere, scratch, variables};
use crate::composition::{LICENCE_FILE, LICENCE_PRODUCT, Reach, device_name, platform_name};
use crate::one_language::Scratch;
use bounty_board_clavren::TRUSTED_KEYS;
use bounty_board_core::log_capture::logs_at;
use bounty_board_http::{Route, testing::Reply, testing::Server};
use bounty_board_licence::{
    LicenceKind, checks::CheckedLicence, ports::LicenceCrypto, testing::KEY,
};
use bounty_board_releases::{GITLAB_RELEASES_ENV, RELEASES_ENV};
use bounty_board_windows::app_version;
use std::{ffi::OsString, sync::Arc};

/// A token signed (wrongly: all zeros) with the key `kid`, for nothing.
fn signed_by(kid: &str) -> String {
    let header = match kid {
        "v1" => "eyJhbGciOiJFZERTQSIsInR5cCI6IkpXVCIsImtpZCI6InYxIn0",
        "v2" => "eyJhbGciOiJFZERTQSIsInR5cCI6IkpXVCIsImtpZCI6InYyIn0",
        _ => "eyJhbGciOiJFZERTQSIsInR5cCI6IkpXVCIsImtpZCI6InRlc3QifQ",
    };
    format!("{header}.e30.{}", "A".repeat(86))
}

/// The app wired on `nowhere` with `pairs` as its environment, and Clavren at `licence_server`.
fn built_with(pairs: &[(&str, &str)], licence_server: &str) -> (Scratch, Built) {
    let mut set = vec![
        (RELEASES_ENV, "http://127.0.0.1:9/latest.json"),
        (GITLAB_RELEASES_ENV, "http://127.0.0.1:9/gitlab.json"),
    ];
    set.extend_from_slice(pairs);
    let reach = Reach {
        route: Route::Direct,
        variables: variables(&set),
        licence_server: licence_server.to_owned(),
        ..nowhere()
    };
    let (scratch, folder) = scratch();
    let built = built_on(&folder, &reach);
    (scratch, built)
}

#[test]
fn test_the_licence_is_clavrens_kept_in_the_data_folder() {
    let clavren = Server::start(|_| Reply::json(503, "{}"));
    let (_scratch, built) = built_with(&[("COMPUTERNAME", "ANA-LAPTOP")], &clavren.origin());
    let licence = &built.services.licence;
    assert_eq!(licence.status().kind, LicenceKind::NeedsActivation);
    let config = licence.config();
    assert_eq!(config.product, LICENCE_PRODUCT);
    assert_eq!(LICENCE_PRODUCT, "bounty-board");
    assert!(config.platform.starts_with("windows-") && config.device_name == "ANA-LAPTOP");
    assert_eq!(config.app_version, app_version());
    // the server is the address the licence was given: an activation goes there, saying what it is for
    let kept = built.services.data_folder.join(LICENCE_FILE);
    assert!(!kept.exists(), "nothing kept before an activation");
    let activated = licence.activate(KEY);
    assert!(activated.is_ok(), "{activated:?}");
    assert!(
        kept.is_file(),
        "the device key is kept in the data folder before it is sent"
    );
    let sent = clavren.calls("/api/v1/activations");
    assert_eq!(sent.len(), 1, "{:?}", clavren.requests());
    let body: serde_json::Value = serde_json::from_slice(&sent[0].body).expect("JSON");
    assert_eq!(body["product"], "bounty-board");
    assert_eq!(body["device_name"], "ANA-LAPTOP");
    assert_eq!(body["platform"], config.platform.as_str());
    #[cfg(windows)]
    assert_eq!(
        Reach::system().licence_server,
        bounty_board_clavren::LICENCE_SERVER
    );
    assert_trusts_only_the_shipped_keys(licence.ports().crypto.as_ref());
    let checked: Arc<dyn CheckedLicence> = licence.clone();
    assert!(Arc::ptr_eq(
        built.services.licence_checks.licence(),
        &checked
    ));
}

/// `crypto` trusts the shipped keys, v1 and v2, and no other.
fn assert_trusts_only_the_shipped_keys(crypto: &dyn LicenceCrypto) {
    let ids: Vec<&str> = TRUSTED_KEYS.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, ["v1", "v2"]);
    for kid in ["v1", "v2"] {
        let refused = crypto.verify_token(&signed_by(kid), LICENCE_PRODUCT, 0);
        let said = refused.expect_err("all zeros").0;
        assert!(said.contains("signature is wrong"), "{kid}: {said}");
    }
    let other = crypto.verify_token(&signed_by("test"), LICENCE_PRODUCT, 0);
    assert!(other.expect_err("not shipped").0.contains("doesn't trust"));
}

#[test]
fn unit_a_damaged_licence_file_in_the_data_folder_is_said_so() {
    // the licence is the file in the data folder, protected for this Windows account: a damaged one is said so
    let (_other, damaged) = scratch();
    let file = damaged.root().join(LICENCE_FILE);
    std::fs::write(&file, b"not a licence").expect("written");
    let (damaged_built, log) = logs_at(tracing::Level::WARN, || built_on(&damaged, &nowhere()));
    let said = format!("{} can't be unprotected", file.display());
    assert!(log.contains(&said), "{log}");
    assert_eq!(
        damaged_built.services.licence.status().kind,
        LicenceKind::NeedsActivation
    );
}

#[test]
fn test_the_scheduler_waits_for_the_licence() {
    let (_scratch, folder) = scratch();
    let built = built_on(&folder, &nowhere());
    built.services.scheduler.trigger_check();
    built.services.scheduler.run_once().expect("an iteration");
    assert!(
        built.services.board.last_run().expect("read").is_none(),
        "no check while unlicensed"
    );
}

#[test]
fn test_the_platform_is_named_as_clavren_expects() {
    for (machine, named) in [
        ("AMD64", "windows-x86_64"),
        ("ARM64", "windows-aarch64"),
        ("", "windows-unknown"),
    ] {
        assert_eq!(platform_name(machine), named);
    }
    let emulated = [
        ("PROCESSOR_ARCHITEW6432", "ARM64"),
        ("PROCESSOR_ARCHITECTURE", "AMD64"),
    ];
    let (_scratch, built) = built_with(&emulated, DEAD);
    assert_eq!(built.services.licence.config().platform, "windows-aarch64");
    let (_scratch, built) = built_with(&[("PROCESSOR_ARCHITECTURE", "AMD64")], DEAD);
    assert_eq!(built.services.licence.config().platform, "windows-x86_64");
}

#[test]
fn test_the_computer_is_named_after_windows_name() {
    let (_scratch, built) = built_with(&[("COMPUTERNAME", "ANA-LAPTOP")], DEAD);
    assert_eq!(built.services.licence.config().device_name, "ANA-LAPTOP");
    assert_eq!(device_name(None), "computer");
    assert_eq!(device_name(Some(OsString::new())), "computer");
}
