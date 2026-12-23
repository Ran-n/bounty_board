/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:22.682882
+ Revised: 	2026/12/21 15:07:45.849289
*/

//! `bounty-board-package`'s command line: which step to run, and what it says when done.

use super::{
    build::{Build, Layout, Mode, Tools, checkout},
    checks::{Expect, check_dist, release_notes, tag_matches},
    signing::sign_release,
};
use crate::assets::Trusted;
use bounty_board_update::names::current_version;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub const USAGE: &str = "Usage:
  bounty-board-package build [--no-build] [--dist <folder>]
  bounty-board-package sign [--dist <folder>]
  bounty-board-package check [--signed] [--dist <folder>]
  bounty-board-package notes <tag>";

/// What the steps need from outside: the programs, the tools' places, the environment and the trusted keys.
pub struct World<'a> {
    pub build: &'a dyn Fn(&Build<'_>) -> Result<Vec<PathBuf>, String>,
    pub run: &'a dyn super::system::Run,
    pub tools: Tools<'a>,
    pub environ: &'a dyn Fn(&str) -> Option<String>,
    pub trusted: Trusted<'a>,
}

/// The step `arguments` ask for, run in `world`; what it says, or why it failed.
pub fn run(arguments: &[&str], world: &World<'_>) -> Result<String, String> {
    match arguments {
        ["build", rest @ ..] => run_build(rest, world),
        ["sign", rest @ ..] => {
            let signed = sign_release(&dist_option(rest)?, world.environ, &world.trusted);
            signed
                .map(|files| report("wrote", &files))
                .map_err(|why| format!("signing failed: {why}"))
        }
        ["check", rest @ ..] => {
            let (expect, rest) = match rest {
                ["--signed", rest @ ..] => (Expect::Signed, rest),
                _ => (Expect::Built, rest),
            };
            let dist = dist_option(rest)?;
            check_dist(&dist, current_version(), expect, &world.trusted)
        }
        ["notes", tag] => notes(&checkout().join("CHANGELOG.md"), tag),
        _ => Err(USAGE.to_owned()),
    }
}

/// `build` with its options `rest`, into cargo's target folder (`CARGO_TARGET_DIR` when set).
fn run_build(rest: &[&str], world: &World<'_>) -> Result<String, String> {
    let (mode, dist) = build_options(rest)?;
    // Cargo reads a relative target folder from the working folder too.
    let target_dir = match (world.environ)("CARGO_TARGET_DIR") {
        Some(folder) => Some(absolute(&folder)?),
        None => None,
    };
    let asked = Build {
        layout: Layout::of_checkout(target_dir, dist),
        mode,
        run: world.run,
        tools: Tools {
            iscc: world.tools.iscc,
            fxc: world.tools.fxc,
        },
    };
    (world.build)(&asked)
        .map(|built| report("built", &built))
        .map_err(|why| format!("build failed: {why}"))
}

/// `--no-build` and `--dist <folder>`, in that order, each optional.
fn build_options(rest: &[&str]) -> Result<(Mode, Option<PathBuf>), String> {
    let (mode, rest) = match rest {
        ["--no-build", rest @ ..] => (Mode::PackOnly, rest),
        _ => (Mode::Full, rest),
    };
    let dist = match rest {
        [] => None,
        ["--dist", folder] => Some(absolute(folder)?),
        _ => return Err(USAGE.to_owned()),
    };
    Ok((mode, dist))
}

/// `--dist <folder>`, or the checkout's `dist`.
pub(crate) fn dist_option(rest: &[&str]) -> Result<PathBuf, String> {
    match rest {
        [] => Ok(checkout().join("dist")),
        ["--dist", folder] => absolute(folder),
        _ => Err(USAGE.to_owned()),
    }
}

/// `folder` from this process's working folder: Inno Setup would read a relative output folder from the script's.
pub(crate) fn absolute(folder: &str) -> Result<PathBuf, String> {
    std::path::absolute(folder).map_err(|error| format!("{folder} isn't a folder name: {error}"))
}

/// The release notes of `tag`, once it is checked to name this checkout's version.
pub fn notes(changelog: &Path, tag: &str) -> Result<String, String> {
    let version = current_version();
    tag_matches(tag, version)?;
    let text = fs::read_to_string(changelog)
        .map_err(|error| format!("{} couldn't be read: {error}", changelog.display()))?;
    release_notes(&text, version).map(|notes| notes.trim_end().to_owned())
}

/// One line per file (`built X (N bytes)`) and a last one counting them and their signatures.
pub fn report(verb: &str, files: &[PathBuf]) -> String {
    let mut lines: Vec<String> = files.iter().map(|file| line(verb, file)).collect();
    let signed = files
        .iter()
        .filter(|file| {
            file.extension()
                .is_some_and(|ext| ext == "minisig" || ext == "sig")
        })
        .count();
    let next = if signed == 0 {
        "sign them with `bounty-board-package sign` on the maintainer's machine before publishing"
    } else {
        "each signature checks out with the keys built into the app"
    };
    lines.push(format!(
        "{} files {verb}, {signed} signed: {next}",
        files.len()
    ));
    lines.join("\n")
}

fn line(verb: &str, file: &Path) -> String {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    match fs::metadata(file) {
        Ok(metadata) => format!("{verb} {name} ({} bytes)", metadata.len()),
        Err(error) => format!("{verb} {name} (its size couldn't be read: {error})"),
    }
}
