/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:50.490376
+ Revised: 	2026/12/23 07:59:07.566103
*/

//! Version numbers of releases, compared as numbers, and which release is worth offering
//! (`tests/domain/test_updates.py`).

use crate::{
    release::{Release, ReleaseState, release_state, update_to_offer},
    version::{Version, parse_version, version_or_none},
};
use proptest::prelude::*;

const PAGE: &str = "https://example.test/releases/v1.0.0";

fn v(text: &str) -> Version {
    parse_version(text).unwrap()
}

/// A release with the files given (each `Some` by default in the Python test).
fn rel_with(version: &str, files: [Option<&str>; 3]) -> Release {
    let [binary, checksum, signature] = files.map(|file| file.map(str::to_owned));
    Release {
        version: v(version),
        page_url: PAGE.to_owned(),
        build: crate::names::Build::Portable,
        binary_url: binary,
        checksum_url: checksum,
        signature_url: signature,
    }
}

fn rel(version: &str) -> Release {
    rel_with(version, [Some("z"), Some("z.b3"), Some("z.minisig")])
}

#[test]
fn test_a_tag_or_a_plain_version_parses() {
    for text in ["v1.2.3", "1.2.3", " 1.2.3 "] {
        assert_eq!(parse_version(text), Ok(Version::new(1, 2, 3)), "{text:?}");
    }
}

#[test]
fn test_anything_else_is_refused() {
    for text in [
        "1.2",
        "v1.2.3-rc1",
        "unknown",
        "",
        "1.2.3.456",
        "V1.2.3",
        "1.x.3",
        "١.٢.٣",
    ] {
        let refused = parse_version(text).unwrap_err();
        assert!(
            refused.to_string().contains("not a version number"),
            "{text:?}"
        );
    }
}

#[test]
fn test_versions_compare_as_numbers_not_text() {
    assert!(v("0.10.0") > v("0.9.0"));
    assert!(v("1.0.0") > v("0.99.99"));
}

#[test]
fn test_a_version_prints_without_the_v() {
    assert_eq!(v("v0.16.1").to_string(), "0.16.1");
}

#[test]
fn test_version_or_none_gives_none_for_text_that_is_no_version() {
    assert_eq!(version_or_none("unknown"), None);
    assert_eq!(version_or_none(""), None);
    assert_eq!(version_or_none("0.1.0"), Some(Version::new(0, 1, 0)));
}

#[test]
fn regression_a_development_build_counts_as_an_unknown_version() {
    // The workspace's own version while the rewrite is built: not a release, so any release is newer.
    assert_eq!(version_or_none("1.0.0-dev.0"), None);
    let release = rel("0.0.1");
    assert_eq!(
        update_to_offer(version_or_none("1.0.0-dev.0").as_ref(), &release, ""),
        Some(&release)
    );
}

proptest! {
    #[test]
    fn property_printing_and_parsing_round_trip(major in 0..=1_000_000_u64, minor in 0..=1_000_000_u64, patch in 0..=1_000_000_u64) {
        let version = Version::new(major, minor, patch);
        prop_assert_eq!(parse_version(&version.to_string()), Ok(version.clone()));
        prop_assert_eq!(parse_version(&format!("v{version}")), Ok(version));
    }

    #[test]
    fn property_the_order_is_the_order_of_the_numbers(
        a in (0..=1_000_000_u64, 0..=1_000_000_u64, 0..=1_000_000_u64),
        b in (0..=1_000_000_u64, 0..=1_000_000_u64, 0..=1_000_000_u64),
    ) {
        let (left, right) = (Version::new(a.0, a.1, a.2), Version::new(b.0, b.1, b.2));
        prop_assert_eq!(left < right, a < b);
        prop_assert_eq!(left == right, a == b);
    }

    #[test]
    fn property_a_release_is_offered_only_when_newer_than_both(
        current in (0..4_u64, 0..4_u64, 0..4_u64),
        latest in (0..4_u64, 0..4_u64, 0..4_u64),
        skipped in (0..4_u64, 0..4_u64, 0..4_u64),
    ) {
        let [current, latest, skipped] =
            [current, latest, skipped].map(|(a, b, c)| Version::new(a, b, c));
        let release = rel(&latest.to_string());
        let offered = update_to_offer(Some(&current), &release, &skipped.to_string()).is_some();
        prop_assert_eq!(offered, latest > current && latest > skipped);
    }
}

#[test]
fn test_what_is_offered() {
    let cases = [
        ("newer", "0.16.1", "0.17.0", "", true),
        ("equal", "0.16.1", "0.16.1", "", false),
        ("older", "0.17.0", "0.16.1", "", false),
        ("skipped", "0.16.1", "0.17.0", "0.17.0", false),
        ("newer than skipped", "0.16.1", "0.18.0", "0.17.0", true),
        ("older than skipped", "0.16.1", "0.17.0", "0.18.0", false),
        ("unreadable skip", "0.16.1", "0.17.0", "garbage", true),
    ];
    for (case, current, latest, skipped, offered) in cases {
        let release = rel(latest);
        let got = update_to_offer(Some(&v(current)), &release, skipped);
        assert_eq!(got == Some(&release), offered, "{case}");
        assert_eq!(got.is_some(), offered, "{case}");
    }
}

#[test]
fn test_with_the_running_version_unknown_any_release_is_offered() {
    let release = rel("0.0.1");
    assert_eq!(update_to_offer(None, &release, ""), Some(&release));
    assert_eq!(update_to_offer(None, &release, "0.0.1"), None);
}

#[test]
fn test_a_release_installs_only_with_the_zip_its_checksum_and_its_signature() {
    assert!(rel("1.0.0").installable());
}

#[test]
fn test_a_newer_release_missing_a_file_is_no_build_and_never_offered() {
    for (case, missing) in ["no binary", "no .b3", "no signature"]
        .into_iter()
        .zip(0..3)
    {
        let mut files = [Some("z"), Some("z.b3"), Some("z.minisig")];
        files[missing] = None;
        let release = rel_with("0.17.0", files);
        assert!(!release.installable(), "{case}");
        assert_eq!(
            release_state(Some(&v("0.16.1")), &release, ""),
            ReleaseState::NoBuild,
            "{case}"
        );
        assert_eq!(
            update_to_offer(Some(&v("0.16.1")), &release, ""),
            None,
            "{case}"
        );
    }
}

#[test]
fn test_release_state() {
    let cases = [
        ("newer", "0.16.1", "0.17.0", "", ReleaseState::Available),
        ("equal", "0.17.0", "0.17.0", "", ReleaseState::UpToDate),
        ("older", "0.18.0", "0.17.0", "", ReleaseState::UpToDate),
        (
            "skipped",
            "0.16.1",
            "0.17.0",
            "0.17.0",
            ReleaseState::Skipped,
        ),
    ];
    for (case, current, latest, skipped, state) in cases {
        assert_eq!(
            release_state(Some(&v(current)), &rel(latest), skipped),
            state,
            "{case}"
        );
    }
}

#[test]
fn test_a_skipped_version_stays_skipped_whatever_its_files() {
    let bare = rel_with("0.17.0", [None, None, None]);
    assert_eq!(
        release_state(Some(&v("0.16.1")), &bare, "0.17.0"),
        ReleaseState::Skipped
    );
}

#[test]
fn test_an_older_release_without_files_is_up_to_date_not_no_build() {
    let bare = rel_with("0.17.0", [None, Some("z.b3"), Some("z.minisig")]);
    assert_eq!(
        release_state(Some(&v("0.18.0")), &bare, ""),
        ReleaseState::UpToDate
    );
}
