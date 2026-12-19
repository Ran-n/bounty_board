/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:55.751705
+ Revised: 	2026/12/15 20:49:55.751705
*/

//! `bounty-board-asset-name`: each of a release's names from the one naming rule, and every request it can't
//! answer refused with the usage.

use crate::asset_name::{NameForm, asked_name, chosen_target, usage};
use bounty_board_update::names::{
    TARGET, TARGETS, asset_name, bridge_zip_name, current_version, installer_name, published_files,
};

#[test]
fn unit_a_named_target_wins_over_the_one_built_for() {
    assert_eq!(
        chosen_target(Some(TARGET), Some("linux-x86_64")),
        Ok(TARGET)
    );
}

#[test]
fn unit_the_built_for_target_is_used_when_none_is_named() {
    assert_eq!(chosen_target(None, Some(TARGET)), Ok(TARGET));
}

#[test]
fn unit_no_target_named_or_built_for_prints_the_usage() {
    let message = chosen_target(None, None).unwrap_err();
    assert!(
        message.starts_with("Usage: bounty-board-asset-name"),
        "{message}"
    );
    assert!(message.contains(TARGET), "{message}");
}

#[test]
fn unit_an_unsupported_target_is_refused_and_the_supported_ones_listed() {
    let message = chosen_target(Some("plan9-mips"), Some(TARGET)).unwrap_err();
    assert!(
        message.starts_with("Unknown target plan9-mips"),
        "{message}"
    );
    assert!(message.ends_with(&TARGETS.join(", ")), "{message}");
}

#[test]
fn unit_each_form_prints_its_own_name() {
    let version = current_version();
    assert_eq!(NameForm::asked_for("--setup"), Some(NameForm::Setup));
    assert_eq!(NameForm::asked_for(TARGET), None);
    assert_eq!(
        asked_name(&[], Some(TARGET)),
        Ok(asset_name(version, TARGET))
    );
    assert_eq!(asked_name(&[TARGET], None), Ok(asset_name(version, TARGET)));
    assert_eq!(
        asked_name(&["--setup", TARGET], None),
        Ok(installer_name(version, TARGET))
    );
    assert_eq!(
        asked_name(&["--bridge"], None),
        Ok(bridge_zip_name(version))
    );
    assert_eq!(
        asked_name(&["--published"], None),
        Ok(published_files(version).join("\n"))
    );
}

#[test]
fn unit_the_published_list_has_both_sets_of_files() {
    let version = current_version();
    let listed = asked_name(&["--published"], None).unwrap();
    let portable = asset_name(version, TARGET);
    let zip = bridge_zip_name(version);
    for name in [
        portable.clone(),
        format!("{portable}.b3"),
        format!("{portable}.minisig"),
        format!("{}.minisig", installer_name(version, TARGET)),
        zip.clone(),
        format!("{zip}.b3"),
        format!("{zip}.sig"),
    ] {
        assert!(
            listed.lines().any(|line| line == name),
            "{name} missing from:\n{listed}"
        );
    }
    assert!(
        !listed.contains(&format!("{zip}.minisig")),
        "the zip is signed in the 0.x format only"
    );
}

#[test]
fn unit_anything_more_than_asked_is_refused() {
    for arguments in [
        &[TARGET, TARGET][..],
        &["--setup", TARGET, "x"],
        &["--bridge", TARGET],
        &["--published", TARGET],
    ] {
        assert_eq!(
            asked_name(arguments, Some(TARGET)),
            Err(usage()),
            "{arguments:?}"
        );
    }
}
