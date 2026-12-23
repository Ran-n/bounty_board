/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:50.011099
+ Revised: 	2026/12/15 20:49:50.011099
*/

//! The release's file names, the build's target and the problems' names and words.

use crate::{
    names::{
        EXECUTABLE, TARGET, asset_name, bridge_signature_name, bridge_zip_name, checksum_name,
        current_version, installer_name, is_bridge_asset, known_target, published_files,
        release_assets, release_target, signature_name,
    },
    ports::{UpdateError, UpdateProblem},
    wording::problem_text_in,
};
use bounty_board_core::log_capture::logs_at;
use std::path::Path;
use tracing::Level;

#[test]
fn unit_every_name_a_release_carries() {
    assert_eq!(
        asset_name("1.2.0", TARGET),
        "bounty-board-1.2.0-windows-x86_64-portable.exe"
    );
    assert_eq!(
        installer_name("1.2.0", TARGET),
        "bounty-board-1.2.0-windows-x86_64-setup.exe"
    );
    assert_eq!(bridge_zip_name("1.2.0"), "bounty-board-1.2.0-windows.zip");
    assert_eq!(checksum_name("x.exe"), "x.exe.b3");
    assert_eq!(signature_name("x.exe"), "x.exe.minisig");
    assert_eq!(bridge_signature_name("x.zip"), "x.zip.sig");
    assert!(is_bridge_asset("x.zip") && !is_bridge_asset("x.exe"));
    assert_eq!(EXECUTABLE, "bounty-board.exe");
}

#[test]
fn unit_a_release_carries_its_builds_and_the_bridge_zip_each_with_its_proof() {
    assert_eq!(
        release_assets("1.2.0"),
        [
            "bounty-board-1.2.0-windows-x86_64-portable.exe",
            "bounty-board-1.2.0-windows-x86_64-setup.exe",
            "bounty-board-1.2.0-windows.zip",
        ]
    );
    let files = published_files("1.2.0");
    assert_eq!(files.len(), 9);
    assert!(files.contains(&"bounty-board-1.2.0-windows.zip.sig".to_owned()));
    assert!(files.contains(&"bounty-board-1.2.0-windows-x86_64-setup.exe.minisig".to_owned()));
    assert!(!files.contains(&"bounty-board-1.2.0-windows.zip.minisig".to_owned()));
}

#[test]
fn unit_source_builds_have_no_target() {
    let _one = super::edges::ENVIRONMENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if option_env!("BOUNTY_BOARD_RELEASE_TARGET").is_none()
        && std::env::var_os("BOUNTY_BOARD_RELEASE_TARGET").is_none()
    {
        assert_eq!(release_target(), None);
    }
    assert_eq!(known_target(None), None);
    assert_eq!(known_target(Some("")), None);
    let (unknown, logs) = logs_at(Level::WARN, || known_target(Some("plan9-mips")));
    assert_eq!(unknown, None);
    assert!(
        logs.is_empty() || logs.contains("build from source"),
        "{logs}"
    );
    assert_eq!(known_target(Some("windows-x86_64")), Some("windows-x86_64"));
    assert_eq!(current_version(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn unit_every_problem_keeps_the_python_apps_name_and_has_words() {
    let translator = bounty_board_i18n::Translator::bundled();
    translator.choose("en");
    for problem in UpdateProblem::ALL {
        assert_eq!(UpdateProblem::named(problem.name()), Some(problem));
        let words = problem_text_in(
            &translator,
            problem,
            Some(Path::new(r"C:\Apps\Bounty Board")),
        );
        assert!(
            !words.is_empty() && !words.starts_with("settings."),
            "{problem}: {words}"
        );
    }
    assert_eq!(UpdateProblem::named("made up"), None);
    let shown = problem_text_in(
        &translator,
        UpdateProblem::NotWritable,
        Some(Path::new(r"C:\Apps")),
    );
    assert!(shown.contains(r"C:\Apps"), "{shown}");
    assert_eq!(
        UpdateError::new(UpdateProblem::Busy, "in use").to_string(),
        "busy: in use"
    );
    assert!(!crate::wording::problem_text(UpdateProblem::Disk, None).is_empty());
}
