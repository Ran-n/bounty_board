/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:45.633552
+ Revised: 	2026/12/20 15:58:45.633552
*/

//! The Credits page names everything that goes into the app.

use super::{made_up::World, shown::show};
use crate::credits::{Credits, Row, works};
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
fn unit_a_licence_opens_and_closes_in_place(cx: &mut TestAppContext) {
    let shown = show(World::new(), cx);
    let services = shown.world.services();
    shown.cx.update(|_, cx| {
        let credits = cx.new(|_| Credits::new(services));
        credits.update(cx, |credits, cx| {
            credits.toggle(Row::Font, cx);
            credits.toggle(Row::Library(3), cx);
            assert_eq!(
                credits.told()["open"],
                serde_json::json!(["Font", "Library(3)"])
            );
            credits.toggle(Row::Font, cx);
            assert_eq!(credits.told()["open"], serde_json::json!(["Library(3)"]));
        });
    });
}
