/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:45.633552
+ Revised: 	2026/12/23 21:55:14.776672
*/

//! The third-party licences: everything that goes into the app, each with its licence, in one text file.

use super::{
    made_up::World,
    shown::{Shown, show},
};
use crate::licences::{FILE, Licences, text, works};
use bounty_board_core::log_capture::logs_at;
use gpui::{AppContext, Entity, TestAppContext};
use std::{
    collections::BTreeSet,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};
use tracing::Level;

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

/// When this fails after a change of the dependencies: `python scripts/rust_credits.py`.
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

/// The file holds every work with its licences, in the language in use, its lines ended as Notepad has always read them.
#[test]
fn unit_the_file_holds_every_work_and_its_licences() {
    let whole = text(works());
    let begins = "Third-party licences\r\n\r\n";
    assert!(whole.starts_with(begins), "{}", &whole[..60]);
    for said in [
        "Material Icons",
        "https://flagcdn.com",
        "OpenStreetMap",
        "Esri",
    ] {
        assert!(whole.contains(said), "{said}");
    }
    for library in &works().libraries {
        let named = format!("\r\n{library} · {}\r\n", library.licence_names());
        assert!(whole.contains(&named), "{library}");
    }
    assert!(!whole.replace("\r\n", "").contains(['\r', '\n']));
}

/// The tab's licences with the data folder at `data`.
fn opening_in(data: &Path, shown: &mut Shown) -> Entity<Licences> {
    let mut services = shown.world.services();
    services.folders.data = data.to_path_buf();
    shown.cx.update(|_, cx| cx.new(|_| Licences::new(services)))
}

fn opened(licences: &Entity<Licences>, shown: &mut Shown) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        shown.cx.run_until_parked();
        let told = shown.cx.update(|_, cx| licences.read(cx).told());
        if told["opening"] == false {
            return;
        }
        assert!(Instant::now() < deadline, "still opening");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[gpui::test]
fn test_the_third_party_licences_are_written_in_the_data_folder_and_opened_once(
    cx: &mut TestAppContext,
) {
    let mut shown = show(World::new(), cx);
    let data = tempfile::tempdir().unwrap();
    let file = data.path().join(FILE);
    std::fs::write(&file, "an older version's").unwrap();
    let licences = opening_in(data.path(), &mut shown);
    shown.cx.update(|_, cx| {
        licences.update(cx, |licences, cx| {
            licences.open(cx);
            licences.open(cx);
        });
    });
    opened(&licences, &mut shown);
    assert_eq!(
        shown.world.opener.opened(),
        std::slice::from_ref(&file),
        "once"
    );
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.len() > 100_000 && !written.contains("an older version's"));
}

#[gpui::test]
fn test_licences_that_cant_be_written_are_told_and_logged(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    let data = tempfile::tempdir().unwrap();
    let licences = opening_in(&data.path().join("gone"), &mut shown);
    let (said, log) = logs_at(Level::ERROR, || {
        shown.cx.update(|_, cx| licences.update(cx, Licences::open));
        shown.failure()
    });
    assert!(
        said.starts_with("Could not open the third-party licences: "),
        "{said}"
    );
    assert!(log.contains(FILE), "{log}");
    assert!(shown.world.opener.opened().is_empty());
}
