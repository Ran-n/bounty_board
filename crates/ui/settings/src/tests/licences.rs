/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:45.633552
+ Revised: 	2026/12/22 17:37:47.513251
*/

//! About's licence fold: the app's own licence, then everything that goes into the app, each with its licence.

use super::{made_up::World, shown::show};
use crate::licences::{Licences, Row, paragraphs, works};
use gpui::{AppContext, TestAppContext};
use std::{collections::BTreeSet, process::Command};

/// What `cargo tree` says goes into the crates of the app on Windows, by name and version.
fn built_with() -> BTreeSet<String> {
    let manifest = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../Cargo.toml");
    let tree = "tree --offline --locked --workspace -e normal --target x86_64-pc-windows-msvc --prefix none --format {p}";
    let done = Command::new(env!("CARGO"))
        .args(tree.split(' '))
        .args(["--manifest-path", manifest])
        .output()
        .expect("cargo runs");
    let errors = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "{errors}");
    let lines = String::from_utf8(done.stdout).expect("text");
    let named = lines.lines().filter_map(|line| {
        let mut words = line.split(' ');
        Some((words.next()?, words.next()?.trim_start_matches('v')))
    });
    named
        .filter(|(name, _)| !name.starts_with("bounty-board"))
        .map(|(name, version)| format!("{name} {version}"))
        .collect()
}

/// When this fails after a change of the dependencies: `uv run python scripts/rust_credits.py`.
#[test]
fn golden_every_library_the_app_is_built_with_is_credited() {
    let credited = works().libraries.iter().map(ToString::to_string);
    let credited: BTreeSet<String> = credited.collect();
    let built = built_with();
    let missing: Vec<_> = built.difference(&credited).collect();
    let gone: Vec<_> = credited.difference(&built).collect();
    assert!(
        missing.is_empty() && gone.is_empty(),
        "run scripts/rust_credits.py; not credited: {missing:?}, no longer used: {gone:?}"
    );
}

#[test]
fn unit_every_credit_has_its_licence_to_read() {
    let works = works();
    assert!(works.font().contains("Apache License"));
    for library in &works.libraries {
        assert!(!library.licence_names().is_empty(), "{library}");
        assert!(works.licences_of(library).len() > 100, "{library}");
    }
}

/// What the script writes down is the licences alone: no folder of the PC it ran on.
#[test]
fn unit_the_credits_name_no_folder() {
    let file = include_str!("../../assets/credits.json");
    for word in [r"\\.cargo", "/.cargo", r":\\Users", "/home/"] {
        assert!(!file.contains(word), "{word}");
    }
}

#[gpui::test]
fn unit_the_fold_and_each_licence_in_it_open_and_close_in_place(cx: &mut TestAppContext) {
    let shown = show(World::new(), cx);
    let services = shown.world.services();
    shown.cx.update(|_, cx| {
        let licences = cx.new(|_| Licences::new(services));
        licences.update(cx, |licences, cx| {
            assert_eq!(licences.told()["shown"], false, "closed, it is one line");
            licences.fold(cx);
            assert_eq!(licences.told()["shown"], true);
            licences.toggle(Row::Font, cx);
            licences.toggle(Row::Library(3), cx);
            assert_eq!(
                licences.told()["open"],
                serde_json::json!(["Font", "Library(3)"])
            );
            licences.toggle(Row::Font, cx);
            assert_eq!(licences.told()["open"], serde_json::json!(["Library(3)"]));
            licences.fold(cx);
            assert_eq!(licences.told()["shown"], false);
        });
    });
}

/// The app's own licence is read whole, a row for each paragraph, from its first line to its last.
#[gpui::test]
fn unit_the_fold_holds_the_whole_licence_file(cx: &mut TestAppContext) {
    let file = include_str!("../../../../../LICENSE");
    let paragraphs = file
        .replace("\r\n", "\n")
        .split("\n\n")
        .filter(|part| !part.trim().is_empty())
        .count();
    let shown = show(World::new(), cx);
    let services = shown.world.services();
    shown.cx.update(|_, cx| {
        let licences = cx.new(|_| Licences::new(services));
        assert_eq!(licences.read(cx).told()["paragraphs"], paragraphs);
    });
    assert!(file.starts_with("PayBack License (PBL)"));
}

/// A licence checked out with CRLF line ends is cut into the same paragraphs as one with LF: no paragraph keeps a
/// blank line of `\r` inside it.
#[test]
fn unit_a_licence_with_crlf_line_ends_has_the_paragraphs_of_one_with_lf() {
    let lf = "PayBack License (PBL)\nVersion 2.0\n\nCopyright\n\n\nPREAMBLE\n";
    let crlf = lf.replace('\n', "\r\n");
    assert_eq!(paragraphs(&crlf), paragraphs(lf));
    assert_eq!(
        paragraphs(lf),
        [
            "PayBack License (PBL)\nVersion 2.0",
            "Copyright",
            "PREAMBLE"
        ]
    );
}
