/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:53.279838
+ Revised: 	2026/12/20 01:41:13.531685
*/

//! The tree is the approved skeleton (docs/design-decisions.md, "Crates in group folders" and "Dependency
//! direction"): every crate sits in `crates/<group>/<name>`, is named after it, and depends only the allowed
//! way. `app/` uses everything; `ui/` uses `model/` and the other `ui/` crates as below, never `platform/`;
//! `platform/` uses `model/` and `platform/`; `model/` uses only `model/`; `tools/` uses `model/` and
//! `platform/`. Only `app/` and `ui/` touch gpui, and `model/` uses no I/O or framework crate (its ports are
//! traits that `platform/` implements). Inside `ui/`, each part of the window uses the shared base and never
//! another part; the base uses none of them, and the shell (`ui/workspace`) is the only one that knows them all.
//!
//! The Python app's `tests/test_architecture.py` checked the same direction on its imports.

use std::{collections::HashMap, fs, path::Path};

#[path = "component_boundaries/caught.rs"]
mod caught;
#[path = "component_boundaries/rules.rs"]
mod rules;

use rules::{Crate, dependencies, layout_violations, shell_gaps, violations};

/// The crates of the window: the base, the shell, the eight tabs and the licence screen.
const WINDOW: [&str; 11] = [
    "alerts",
    "events",
    "licence",
    "map",
    "players",
    "products",
    "settings",
    "shared",
    "stores",
    "tournaments",
    "workspace",
];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("the repository")
}

fn crates() -> Vec<Crate> {
    let mut found = Vec::new();
    for group in fs::read_dir(root().join("crates")).expect("the crates folder") {
        let group = group.expect("a group folder").path();
        for folder in fs::read_dir(&group).expect("a readable group") {
            found.push(read_crate(&group, &folder.expect("a crate folder").path()));
        }
    }
    found
}

fn read_crate(group: &Path, folder: &Path) -> Crate {
    let text = fs::read_to_string(folder.join("Cargo.toml")).expect("a crate manifest");
    let name = |path: &Path| path.file_name().unwrap().to_string_lossy().into_owned();
    Crate {
        group: name(group),
        folder: name(folder),
        package: package_name(&text),
        deps: dependencies(&text),
    }
}

fn package_name(manifest: &str) -> String {
    manifest
        .lines()
        .find_map(|line| line.trim().strip_prefix("name = "))
        .expect("a package name")
        .trim_matches('"')
        .to_owned()
}

fn groups_of(crates: &[Crate]) -> HashMap<String, String> {
    crates
        .iter()
        .map(|krate| (krate.package.clone(), krate.group.clone()))
        .collect()
}

#[test]
fn unit_every_crate_sits_in_a_group_and_is_named_after_its_folder() {
    let crates = crates();
    assert!(
        crates.len() >= 30,
        "the crates were found: {}",
        crates.len()
    );
    let wrong = layout_violations(&crates);
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(
        !root().join("src/lib.rs").exists(),
        "no crate is left in src/"
    );
}

#[test]
fn unit_layer_dependencies() {
    let crates = crates();
    let groups = groups_of(&crates);
    let wrong: Vec<String> = crates
        .iter()
        .flat_map(|krate| violations(krate, &groups))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn unit_domain_has_no_io_or_framework_imports() {
    let crates = crates();
    let groups = groups_of(&crates);
    let models: Vec<&Crate> = crates
        .iter()
        .filter(|krate| krate.group == "model")
        .collect();
    assert!(models.len() >= 13, "the model crates were found");
    let wrong: Vec<String> = models
        .into_iter()
        .flat_map(|krate| violations(krate, &groups))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn unit_only_the_shell_knows_every_part_of_the_window() {
    let crates = crates();
    let gaps = shell_gaps(&crates);
    assert!(gaps.is_empty(), "{gaps:#?}");
    let mut window: Vec<&str> = crates
        .iter()
        .filter(|krate| krate.group == "ui")
        .map(|krate| krate.folder.as_str())
        .collect();
    window.sort_unstable();
    assert_eq!(
        window, WINDOW,
        "docs/rust-port-map.md, \"Phase 3: the window\""
    );
}

#[test]
fn unit_every_workspace_dependency_of_the_app_is_a_crate_of_the_tree() {
    let manifest = fs::read_to_string(root().join("Cargo.toml")).expect("the workspace manifest");
    let packages = groups_of(&crates());
    let named: Vec<String> = manifest
        .lines()
        .filter_map(|line| line.split_once(" = { path = "))
        .map(|(name, _)| name.trim().to_owned())
        .collect();
    let unknown: Vec<&String> = named
        .iter()
        .filter(|name| !packages.contains_key(*name))
        .collect();
    assert!(unknown.is_empty(), "no crate for {unknown:?}");
    let missing: Vec<&String> = packages
        .keys()
        .filter(|name| !named.contains(name))
        .collect();
    assert!(
        missing.is_empty(),
        "not in [workspace.dependencies]: {missing:?}"
    );
}
