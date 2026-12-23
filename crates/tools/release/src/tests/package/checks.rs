/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:23.445753
+ Revised: 	2026/12/23 07:34:38.283507
*/

//! What a release is held to: the tag, the CHANGELOG section, Windows' numeric version and the folder of files.

use crate::{
    assets::Trusted,
    bridge::BridgeVerifier,
    package::{
        checks::{
            Expect, built_files, check_dist, numeric_version, release_notes, tag_matches,
            write_checksum,
        },
        cli::notes,
    },
};
use bounty_board_update::names::{current_version, published_files, release_assets};
use std::fs;

const CHANGELOG: &str = "# Changelog\n\n---\n\n## [Unreleased]\n\n- Coming\n\n## [1.2.3] — 2026-12-24\n\n### Added\n\n- Added a thing\n\n---\n\n## [1.2.2] — 2026-12-01\n\n- Older\n\n## [1.2.30]\n\n- Not this one\n";

#[test]
fn unit_windows_gets_the_version_without_its_pre_release() {
    assert_eq!(numeric_version("1.0.0-dev.0"), "1.0.0");
    assert_eq!(numeric_version("1.2.3+build.5"), "1.2.3");
    assert_eq!(numeric_version("0.19.0"), "0.19.0");
}

#[test]
fn unit_the_tag_must_name_this_version() {
    assert_eq!(tag_matches("v1.2.3", "1.2.3"), Ok(()));
    for tag in ["1.2.3", "v1.2.4", "v1.2.3-rc.1", "release-1.2.3"] {
        let error = tag_matches(tag, "1.2.3").unwrap_err();
        assert_eq!(
            error,
            format!(
                "the tag {tag} doesn't match the version in Cargo.toml (1.2.3): tag v1.2.3, or bump the version"
            )
        );
    }
}

#[test]
fn unit_the_release_notes_are_the_versions_changelog_section() {
    assert_eq!(
        release_notes(CHANGELOG, "1.2.3").unwrap(),
        "### Added\n\n- Added a thing\n"
    );
    assert_eq!(release_notes(CHANGELOG, "1.2.2").unwrap(), "- Older\n");
    assert_eq!(
        release_notes(CHANGELOG, "1.2.30").unwrap(),
        "- Not this one\n",
        "a heading without a date"
    );
    assert_eq!(
        release_notes(CHANGELOG, "1.2").unwrap_err(),
        "CHANGELOG.md has no section for 1.2"
    );
    assert_eq!(
        release_notes("## [9.9.9]\n\n---\n## [9.9.8]\n", "9.9.9").unwrap_err(),
        "CHANGELOG.md has no section for 9.9.9",
        "an empty one"
    );
}

#[test]
fn unit_the_notes_step_checks_the_tag_then_reads_the_changelog() {
    let folder = tempfile::tempdir().unwrap();
    let changelog = folder.path().join("CHANGELOG.md");
    let version = current_version();
    fs::write(
        &changelog,
        format!("## [{version}] — 2026-12-24\n\n- Shipped\n"),
    )
    .unwrap();
    assert_eq!(
        notes(&changelog, &format!("v{version}")).unwrap(),
        "- Shipped"
    );
    assert!(
        notes(&changelog, "v0.0.0")
            .unwrap_err()
            .starts_with("the tag v0.0.0")
    );
    let gone = folder.path().join("gone.md");
    assert!(
        notes(&gone, &format!("v{version}"))
            .unwrap_err()
            .contains("couldn't be read")
    );
    // The real one has the section of every released version.
    assert_eq!(
        release_notes(
            &fs::read_to_string(crate::package::build::checkout().join("CHANGELOG.md")).unwrap(),
            "0.19.0"
        )
        .unwrap()
        .lines()
        .next(),
        Some("### Added")
    );
}

fn trusted_nothing() -> BridgeVerifier {
    BridgeVerifier::new(&[]).unwrap()
}

/// `dist` holding this version's assets with their `.b3`.
fn built(dist: &std::path::Path) {
    for asset in release_assets(current_version()) {
        let path = dist.join(&asset);
        fs::write(&path, format!("bytes of {asset}")).unwrap();
        write_checksum(&path).unwrap();
    }
}

#[test]
fn unit_a_built_folder_holds_exactly_the_assets_and_their_checksums() {
    let folder = tempfile::tempdir().unwrap();
    let bridge = trusted_nothing();
    let trusted = Trusted {
        release: &[],
        bridge: &bridge,
    };
    built(folder.path());
    let version = current_version();
    let said = check_dist(folder.path(), version, Expect::Built, &trusted).unwrap();
    assert!(
        said.ends_with(&format!(
            "the 6 files of Bounty Board {version} are all there and check out"
        )),
        "{said}"
    );
    assert_eq!(built_files(version).len(), 6);
    fs::write(folder.path().join("notes.md"), "x").unwrap();
    assert!(
        check_dist(folder.path(), version, Expect::Built, &trusted)
            .unwrap_err()
            .ends_with("also holds notes.md")
    );
    fs::remove_file(folder.path().join("notes.md")).unwrap();
    let portable = folder.path().join(&release_assets(version)[0]);
    fs::write(&portable, "changed after its checksum").unwrap();
    let error = check_dist(folder.path(), version, Expect::Built, &trusted).unwrap_err();
    assert!(
        error.ends_with(&format!(
            "its {}.b3 doesn't match it",
            release_assets(version)[0]
        )),
        "{error}"
    );
    fs::remove_file(&portable).unwrap();
    let error = check_dist(folder.path(), version, Expect::Built, &trusted).unwrap_err();
    assert!(
        error.ends_with(&format!("lacks {}", release_assets(version)[0])),
        "{error}"
    );
}

#[test]
fn unit_a_folder_to_publish_needs_every_signature() {
    let folder = tempfile::tempdir().unwrap();
    let bridge = trusted_nothing();
    let trusted = Trusted {
        release: &[],
        bridge: &bridge,
    };
    built(folder.path());
    let error = check_dist(folder.path(), current_version(), Expect::Signed, &trusted).unwrap_err();
    let signatures: Vec<String> = published_files(current_version())
        .into_iter()
        .filter(|name| name.ends_with("sig"))
        .collect();
    assert!(
        error.ends_with(&format!("lacks {}", signatures.join(", "))),
        "{error}"
    );
    let gone = folder.path().join("gone");
    assert!(
        check_dist(&gone, current_version(), Expect::Built, &trusted)
            .unwrap_err()
            .contains("couldn't be read")
    );
    assert!(
        write_checksum(&gone)
            .unwrap_err()
            .contains("couldn't be read")
    );
}

/// Whether `line` is a version heading as the changelog writes them: `## [Unreleased]`, or `## [x.y.z] — YYYY-MM-DD`.
fn is_changelog_heading(line: &str) -> bool {
    if line == "## [Unreleased]" {
        return true;
    }
    let Some((version, date)) = line
        .strip_prefix("## [")
        .and_then(|rest| rest.split_once("] — "))
    else {
        return false;
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let version: Vec<&str> = version.split('.').collect();
    let date: Vec<&str> = date.split('-').collect();
    version.len() == 3
        && version.iter().all(|part| digits(part))
        && date.len() == 3
        && [4, 2, 2]
            .iter()
            .zip(&date)
            .all(|(width, part)| part.len() == *width && digits(part))
}

#[test]
fn unit_a_changelog_heading_is_the_version_an_em_dash_and_its_date() {
    assert!(is_changelog_heading("## [Unreleased]"));
    assert!(is_changelog_heading("## [1.0.0] — 2026-12-23"));
    assert!(!is_changelog_heading("## [1.0.0] - 2026-12-23"));
    assert!(!is_changelog_heading("## [1.0] — 2026-12-23"));
    assert!(!is_changelog_heading("## [1.0.0] — 26-12-23"));
    assert!(!is_changelog_heading("## [1.0.0]"));
}

/// The changelog keeps one shape: em-dashed version headings, and bullets without a closing full stop.
#[test]
fn contract_the_changelog_keeps_its_headings_and_bullets() {
    let changelog = include_str!("../../../../../../CHANGELOG.md");
    let headings: Vec<&str> = changelog
        .lines()
        .filter(|line| line.starts_with("## "))
        .collect();
    assert!(headings.len() > 1, "the changelog has its versions");
    for heading in headings {
        assert!(is_changelog_heading(heading), "{heading}");
    }
    let mut bullet = String::new();
    let mut ends = Vec::new();
    for line in changelog.lines().chain([""]) {
        if line.starts_with("  ") && !bullet.is_empty() {
            bullet = line.trim().to_owned();
            continue;
        }
        if !bullet.is_empty() {
            ends.push(std::mem::take(&mut bullet));
        }
        if let Some(text) = line.strip_prefix("- ") {
            bullet = text.to_owned();
        }
    }
    assert!(ends.len() > 20, "the changelog has its bullets");
    for end in ends {
        assert!(!end.ends_with('.'), "a bullet ends with a full stop: {end}");
    }
}
