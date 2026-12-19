/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:53.316718
+ Revised: 	2026/12/15 12:17:40.604205
*/

//! The rules of the tree, apart from reading it, so each can be shown catching a broken tree (`caught.rs`).

use std::collections::HashMap;

/// The group folders under `crates/`.
pub const GROUPS: [&str; 5] = ["app", "model", "ui", "platform", "tools"];
/// The `ui/` crates that are not a part of the window.
const SHARED: &str = "shared";
const SHELL: &str = "workspace";
/// Crates `model/` must not use: they reach the OS, the network or a framework, which `platform/` (or `ui/`)
/// does behind the model's ports.
const NOT_IN_MODEL: [&str; 12] = [
    "gpui",
    "ureq",
    "rusqlite",
    "keyring",
    "lettre",
    "tray-icon",
    "wry",
    "windows",
    "windows-sys",
    "self-replace",
    "scraper",
    "raw-window-handle",
];

/// One crate as the tree and its manifest describe it.
pub struct Crate {
    pub group: String,
    pub folder: String,
    pub package: String,
    pub deps: Vec<String>,
}

/// The package names a manifest depends on (normal, dev, build and target-specific dependencies), however it
/// names them: `x.workspace = true`, `x = "1"`, `x = { … }`, a `[dependencies.x]` table, and `alias = { package
/// = "x" }`.
pub fn dependencies(manifest: &str) -> Vec<String> {
    let mut section = "";
    let mut names = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            section = line;
            if let Some(name) = table_dependency(line) {
                names.push(name);
            }
        } else if section.ends_with("dependencies]")
            && let Some((name, rest)) = line.split_once(['=', '.'])
        {
            names.push(renamed(rest).unwrap_or_else(|| name.trim().to_owned()));
        }
    }
    names
}

/// `x` in a `[dependencies.x]` (or `[target.….dev-dependencies.x]`) header.
fn table_dependency(header: &str) -> Option<String> {
    let inner = header.trim_matches(['[', ']']);
    let (_, name) = inner.rsplit_once("dependencies.")?;
    Some(name.trim_matches('"').to_owned())
}

/// The real package of an entry that renames it: `{ package = "x", … }`.
fn renamed(entry: &str) -> Option<String> {
    let (_, after) = entry.split_once("package")?;
    let value = after.trim_start().strip_prefix('=')?.trim_start();
    value
        .strip_prefix('"')?
        .split('"')
        .next()
        .map(str::to_owned)
}

/// The package a crate in `group/folder` must be called.
pub fn expected_package(group: &str, folder: &str) -> Option<String> {
    match group {
        "app" => Some("bounty-board".to_owned()).filter(|_| folder == "bounty-board"),
        "ui" => Some(format!("bounty-board-ui-{folder}")),
        "model" | "platform" | "tools" => Some(format!("bounty-board-{folder}")),
        _ => None,
    }
}

/// Whether a crate in `group` may depend on a crate in `target`.
pub fn may_use(group: &str, target: &str) -> bool {
    match group {
        "app" => true,
        "ui" => matches!(target, "ui" | "model"),
        "model" => target == "model",
        "platform" | "tools" => matches!(target, "model" | "platform"),
        _ => false,
    }
}

/// What is wrong with `krate`'s dependencies, given each Bounty Board package's group.
pub fn violations(krate: &Crate, groups: &HashMap<String, String>) -> Vec<String> {
    let mut wrong = Vec::new();
    for dep in krate.deps.iter().filter(|dep| **dep != krate.package) {
        if let Some(target) = groups.get(dep) {
            if !may_use(&krate.group, target) {
                wrong.push(format!(
                    "{} ({}) uses {dep} ({target})",
                    krate.package, krate.group
                ));
            }
        } else if forbidden_outside(&krate.group, dep) {
            wrong.push(format!("{} ({}) uses {dep}", krate.package, krate.group));
        }
    }
    if krate.group == "ui" {
        wrong.extend(ui_violations(krate));
    }
    wrong
}

/// Whether a third-party crate is out of bounds for `group`.
fn forbidden_outside(group: &str, dep: &str) -> bool {
    match group {
        "model" => NOT_IN_MODEL.contains(&dep),
        "platform" | "tools" => dep.starts_with("gpui"),
        _ => false,
    }
}

/// What is wrong between the window's parts, the shared base and the shell.
fn ui_violations(krate: &Crate) -> Vec<String> {
    let parts: Vec<&String> = krate
        .deps
        .iter()
        .filter(|dep| is_part(dep) && **dep != krate.package)
        .collect();
    match krate.folder.as_str() {
        SHELL => Vec::new(),
        SHARED if !parts.is_empty() => vec![format!("the shared base uses {parts:?}")],
        SHARED => Vec::new(),
        _ if !parts.is_empty() => vec![format!("{} uses another part: {parts:?}", krate.package)],
        _ if !krate.deps.iter().any(|dep| dep == "bounty-board-ui-shared") => {
            vec![format!(
                "{} doesn't build on bounty-board-ui-shared",
                krate.package
            )]
        }
        _ => Vec::new(),
    }
}

/// Whether `package` is one part of the window (a `ui/` crate other than the base; the shell is one too, which
/// no other part may use).
fn is_part(package: &str) -> bool {
    package.starts_with("bounty-board-ui-") && package != "bounty-board-ui-shared"
}

/// What is wrong with a crate's place: the group it is in and the package name its folder implies.
pub fn layout_violations(crates: &[Crate]) -> Vec<String> {
    let mut wrong = Vec::new();
    for krate in crates {
        if !GROUPS.contains(&krate.group.as_str()) {
            wrong.push(format!("{} is in no group", krate.folder));
        }
        let expected = expected_package(&krate.group, &krate.folder);
        if expected.as_deref() != Some(krate.package.as_str()) {
            wrong.push(format!(
                "crates/{}/{} is named {}, not {expected:?}",
                krate.group, krate.folder, krate.package
            ));
        }
    }
    wrong
}

/// The window's parts that the shell does not build (or the shell is missing).
pub fn shell_gaps(crates: &[Crate]) -> Vec<String> {
    let Some(shell) = crates
        .iter()
        .find(|krate| krate.group == "ui" && krate.folder == SHELL)
    else {
        return vec!["there is no shell".to_owned()];
    };
    crates
        .iter()
        .filter(|krate| krate.group == "ui" && krate.folder != SHELL && is_part(&krate.package))
        .filter(|part| !shell.deps.contains(&part.package))
        .map(|part| format!("the shell doesn't build {}", part.package))
        .collect()
}
