/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:53.366225
+ Revised: 	2026/12/15 12:17:40.568254
*/

//! Each rule of `rules.rs` shown catching a made-up broken tree, so a rule that silently stopped working (or the
//! empty skeletons passing it vacuously) can't hide a real violation.

use std::collections::HashMap;

use super::rules::{
    Crate, dependencies, expected_package, layout_violations, may_use, shell_gaps, violations,
};

fn krate(group: &str, folder: &str, deps: &[&str]) -> Crate {
    Crate {
        group: group.to_owned(),
        folder: folder.to_owned(),
        package: expected_package(group, folder).unwrap_or_else(|| folder.to_owned()),
        deps: deps.iter().map(|dep| (*dep).to_owned()).collect(),
    }
}

/// The made-up tree's packages and their groups.
fn groups() -> HashMap<String, String> {
    [
        ("bounty-board-core", "model"),
        ("bounty-board-alerts", "model"),
        ("bounty-board-http", "platform"),
        ("bounty-board-notify", "platform"),
        ("bounty-board-ui-shared", "ui"),
        ("bounty-board-ui-workspace", "ui"),
        ("bounty-board-ui-stores", "ui"),
        ("bounty-board-ui-map", "ui"),
        ("bounty-board-release", "tools"),
        ("bounty-board", "app"),
    ]
    .into_iter()
    .map(|(package, group)| (package.to_owned(), group.to_owned()))
    .collect()
}

fn caught(krate: &Crate) -> bool {
    !violations(krate, &groups()).is_empty()
}

#[test]
fn unit_every_way_of_importing_a_layer_is_seen() {
    let manifest = r#"
[package]
name = "bounty-board-alerts"

[dependencies]
# a comment = "not a dependency"
bounty-board-core.workspace = true
serde = { version = "1", features = ["derive"] }
regex = "1"
notifier = { package = "bounty-board-notify", path = "../../platform/notify" }

[dependencies.bounty-board-http]
workspace = true

[target.'cfg(windows)'.dependencies]
windows-sys.workspace = true

[dev-dependencies]
proptest.workspace = true

[build-dependencies]
winresource.workspace = true
"#;
    let expected = [
        "bounty-board-core",
        "serde",
        "regex",
        "bounty-board-notify",
        "bounty-board-http",
        "windows-sys",
        "proptest",
        "winresource",
    ];
    assert_eq!(dependencies(manifest), expected);
}

/// Edges of the made-up tree: (group, folder, what it uses, whether that breaks the direction).
const EDGES: [(&str, &str, &[&str], bool); 8] = [
    ("model", "alerts", &["bounty-board-http"], true),
    (
        "ui",
        "stores",
        &["bounty-board-ui-shared", "bounty-board-notify"],
        true,
    ),
    ("platform", "http", &["bounty-board-ui-shared"], true),
    ("tools", "release", &["bounty-board"], true),
    ("model", "core", &["bounty-board-release"], true),
    (
        "platform",
        "notify",
        &["bounty-board-http", "bounty-board-core"],
        false,
    ),
    (
        "tools",
        "release",
        &["bounty-board-http", "bounty-board-core"],
        false,
    ),
    (
        "app",
        "bounty-board",
        &["bounty-board-ui-map", "bounty-board-http"],
        false,
    ),
];

#[test]
fn unit_the_direction_is_caught_when_broken() {
    for (group, folder, deps, broken) in EDGES {
        assert_eq!(
            caught(&krate(group, folder, deps)),
            broken,
            "{group}/{folder} → {deps:?}"
        );
    }
    assert!(
        !may_use("elsewhere", "model"),
        "a crate in no group may use nothing"
    );
}

#[test]
fn unit_domain_has_no_io_or_framework_imports_is_caught_when_broken() {
    for io in ["gpui", "ureq", "rusqlite", "keyring", "wry", "windows-sys"] {
        assert!(caught(&krate("model", "alerts", &[io])), "model uses {io}");
    }
    assert!(
        caught(&krate("platform", "notify", &["gpui"])),
        "platform uses gpui"
    );
    assert!(
        caught(&krate("tools", "release", &["gpui"])),
        "tools uses gpui"
    );
    assert!(!caught(&krate(
        "model",
        "alerts",
        &["serde", "jiff", "regex"]
    )));
}

#[test]
fn unit_the_window_s_parts_are_caught_when_they_cross() {
    let part = |deps: &[&str]| krate("ui", "stores", deps);
    assert!(
        caught(&part(&["bounty-board-ui-shared", "bounty-board-ui-map"])),
        "a part uses another"
    );
    assert!(
        caught(&part(&[
            "bounty-board-ui-shared",
            "bounty-board-ui-workspace"
        ])),
        "a part uses the shell"
    );
    assert!(caught(&part(&["gpui"])), "a part without the shared base");
    assert!(
        caught(&krate("ui", "shared", &["bounty-board-ui-map"])),
        "the base uses a part"
    );
    assert!(!caught(&krate(
        "ui",
        "shared",
        &["gpui", "bounty-board-core"]
    )));
    assert!(!caught(&part(&[
        "bounty-board-ui-shared",
        "bounty-board-alerts"
    ])));
    let shell = krate(
        "ui",
        "workspace",
        &["bounty-board-ui-stores", "bounty-board-ui-shared"],
    );
    assert!(!caught(&shell), "the shell knows the parts");
}

#[test]
fn unit_a_misplaced_or_misnamed_crate_is_caught() {
    let mut misnamed = krate("model", "alerts", &[]);
    misnamed.package = "alerts".to_owned();
    let wrong = layout_violations(&[
        misnamed,
        krate("lib", "odd", &[]),
        krate("app", "other", &[]),
    ]);
    assert_eq!(wrong.len(), 4, "{wrong:#?}");
    assert!(
        layout_violations(&[krate("ui", "map", &[]), krate("app", "bounty-board", &[])]).is_empty()
    );
}

#[test]
fn unit_a_part_the_shell_does_not_build_is_caught() {
    let part = krate("ui", "map", &["bounty-board-ui-shared"]);
    let shell = krate("ui", "workspace", &["bounty-board-ui-shared"]);
    assert_eq!(
        shell_gaps(&[part, shell]),
        ["the shell doesn't build bounty-board-ui-map"]
    );
    assert_eq!(
        shell_gaps(&[krate("ui", "map", &[])]),
        ["there is no shell"]
    );
}
