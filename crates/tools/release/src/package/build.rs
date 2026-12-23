/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:22.425781
+ Revised: 	2026/12/21 14:32:22.425781
*/

//! The release build itself, step by step: everything that can stop it is checked before cargo runs for minutes.

use super::{
    CARGO_BUILD, HELPER, ICON, INSTALLER_SCRIPT, LICENCE_FILE, RELEASE_TARGET_ENV, TARGET,
    checks::write_checksum,
    fxc::FXC_ENV,
    inno::Installer,
    system::{Output, Ran, Run, Step, failed, own_child_env},
};
use bounty_board_update::names::{
    EXECUTABLE, TARGET as WINDOWS, asset_name, bridge_zip_name, current_version,
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use zip::{CompressionMethod, write::SimpleFileOptions};

/// Where a build reads and writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// The checkout.
    pub root: PathBuf,
    /// Cargo's release folder, where `bounty-board.exe` and `pythonw.exe` are built.
    pub binaries: PathBuf,
    /// Where the release's files are written.
    pub dist: PathBuf,
}

impl Layout {
    /// This checkout's, with cargo's target folder from `target_dir` (`CARGO_TARGET_DIR`) when set, and `dist` when
    /// given (else the checkout's `dist`).
    pub fn of_checkout(target_dir: Option<PathBuf>, dist: Option<PathBuf>) -> Self {
        let root = checkout();
        let target = target_dir.unwrap_or_else(|| root.join("target"));
        Self {
            binaries: target.join("release"),
            dist: dist.unwrap_or_else(|| root.join("dist")),
            root,
        }
    }

    fn file(&self, parts: &[&str]) -> PathBuf {
        parts
            .iter()
            .fold(self.root.clone(), |path, part| path.join(part))
    }
}

/// The checkout this tool was built from.
pub fn checkout() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .ancestors()
        .nth(3)
        .unwrap_or(manifest)
        .to_path_buf()
}

/// Whether cargo builds the release first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Build, then pack.
    Full,
    /// Pack the release build already in [`Layout::binaries`].
    PackOnly,
}

/// The tools a build finds before it starts.
pub struct Tools<'a> {
    /// Inno Setup's compiler.
    pub iscc: &'a dyn Fn() -> Result<PathBuf, String>,
    /// gpui's shader compiler, for cargo's build.
    pub fxc: &'a dyn Fn() -> Result<PathBuf, String>,
}

/// One release build.
pub struct Build<'a> {
    pub layout: Layout,
    pub mode: Mode,
    pub run: &'a dyn Run,
    pub tools: Tools<'a>,
}

/// What the checkout must hold for a build.
struct Sources {
    licence: PathBuf,
    icon: PathBuf,
    script: PathBuf,
}

/// The release's files, each followed by its `.b3`: the portable executable, the installer, the bridge zip.
pub fn build(build: &Build<'_>) -> Result<Vec<PathBuf>, String> {
    let version = current_version();
    // Before cargo, which takes minutes: a missing compiler or file stops at once.
    let iscc = (build.tools.iscc)()?;
    let sources = sources(&build.layout)?;
    tracing::info!(target: TARGET, "building Bounty Board {version} for Windows");
    if build.mode == Mode::Full {
        let fxc = (build.tools.fxc)()?;
        cargo_build(build, &fxc)?;
    }
    let (program, helper) = built_programs(&build.layout)?;
    answers_its_version(build.run, &program, version)?;
    let dist = &build.layout.dist;
    fs::create_dir_all(dist)
        .map_err(|error| format!("{} couldn't be made: {error}", dist.display()))?;
    let portable = dist.join(asset_name(version, WINDOWS));
    copy(&program, &portable)?;
    let files = [
        (EXECUTABLE, program.as_path()),
        (HELPER, &helper),
        (LICENCE_FILE, &sources.licence),
    ];
    let bridge = pack(&dist.join(bridge_zip_name(version)), &files)?;
    let installer = Installer {
        script: &sources.script,
        binary: &program,
        icon: &sources.icon,
        dist,
        version,
    };
    let setup = compile(build, &iscc, &installer)?;
    with_checksums(&[portable, setup, bridge])
}

/// The licence, icon and installer script, each checked to be there.
fn sources(layout: &Layout) -> Result<Sources, String> {
    let there = |path: PathBuf, why: &str| {
        if path.is_file() {
            Ok(path)
        } else {
            Err(format!("{} is missing: {why}", path.display()))
        }
    };
    Ok(Sources {
        licence: there(
            layout.file(&[LICENCE_FILE]),
            "the bridge zip ships the licence beside the app",
        )?,
        icon: there(layout.file(&ICON), "the installer shows the app's icon")?,
        script: there(
            layout.file(&INSTALLER_SCRIPT),
            "the installer is compiled from it",
        )?,
    })
}

/// `cargo build --release` of the app and the bridge's helper, as a release for Windows, with `fxc` named for gpui.
fn cargo_build(build: &Build<'_>, fxc: &Path) -> Result<(), String> {
    let fxc = fxc.display().to_string();
    let step = Step {
        program: PathBuf::from("cargo"),
        args: CARGO_BUILD.map(str::to_owned).to_vec(),
        cwd: build.layout.root.clone(),
        env: own_child_env(&[(RELEASE_TARGET_ENV, WINDOWS), (FXC_ENV, &fxc)]),
        output: Output::Shown,
    };
    tracing::info!(target: TARGET, "cargo {}", step.args.join(" "));
    checked(build.run, &step).map(drop)
}

/// Runs `step`; its end, or why it failed.
fn checked(run: &dyn Run, step: &Step) -> Result<Ran, String> {
    let ran = run.run(step);
    match failed(step, &ran) {
        Some(why) => Err(why),
        None => ran.map_err(|error| error.to_string()),
    }
}

/// The release program and the helper cargo built.
fn built_programs(layout: &Layout) -> Result<(PathBuf, PathBuf), String> {
    let found = |name: &str| {
        let path = layout.binaries.join(name);
        if path.is_file() {
            Ok(path)
        } else {
            Err(format!(
                "{} not found: the release build did not finish",
                path.display()
            ))
        }
    };
    Ok((found(EXECUTABLE)?, found(HELPER)?))
}

/// Checks `program --version` is this checkout's version: a stale build in the folder never ships.
fn answers_its_version(run: &dyn Run, program: &Path, version: &str) -> Result<(), String> {
    let step = Step {
        program: program.to_path_buf(),
        args: vec!["--version".to_owned()],
        cwd: program.parent().unwrap_or(program).to_path_buf(),
        env: own_child_env(&[]),
        output: Output::Kept,
    };
    let answer = checked(run, &step)?;
    let expected = format!("Bounty Board {version}");
    if answer.stdout.trim() == expected {
        return Ok(());
    }
    Err(format!(
        "{} answers {:?} to --version, not {expected:?}: build it again",
        program.display(),
        answer.stdout.trim()
    ))
}

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    fs::copy(from, to).map(drop).map_err(|error| {
        format!(
            "{} couldn't be copied to {}: {error}",
            from.display(),
            to.display()
        )
    })
}

/// Writes the zip `archive` holding each `(name in the zip, file)`, at its top; its path.
pub fn pack(archive: &Path, files: &[(&str, &Path)]) -> Result<PathBuf, String> {
    let failed = |error: &dyn std::fmt::Display| {
        format!("{} couldn't be written: {error}", archive.display())
    };
    let file = fs::File::create(archive).map_err(|error| failed(&error))?;
    let mut zip = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(9));
    for (name, path) in files {
        let bytes = fs::read(path)
            .map_err(|error| format!("{} couldn't be read: {error}", path.display()))?;
        zip.start_file(*name, options)
            .map_err(|error| failed(&error))?;
        zip.write_all(&bytes).map_err(|error| failed(&error))?;
    }
    zip.finish().map_err(|error| failed(&error))?;
    Ok(archive.to_path_buf())
}

/// Compiles the installer into `dist`; its path. A setup left from an earlier build is deleted first, so a compile
/// that writes none can't ship the old one.
fn compile(build: &Build<'_>, iscc: &Path, installer: &Installer<'_>) -> Result<PathBuf, String> {
    let setup = installer.dist.join(installer.setup_name());
    match fs::remove_file(&setup) {
        Ok(()) => {
            tracing::info!(target: TARGET, "removed {}, left from an earlier build", setup.display())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("{} couldn't be removed: {error}", setup.display())),
    }
    tracing::info!(target: TARGET, "compiling the installer with {}", iscc.display());
    let step = Step {
        program: iscc.to_path_buf(),
        args: installer.arguments(),
        cwd: build.layout.root.clone(),
        env: own_child_env(&[]),
        output: Output::Shown,
    };
    checked(build.run, &step)?;
    if !setup.is_file() {
        return Err(format!("Inno Setup did not write {}", setup.display()));
    }
    Ok(setup)
}

/// `assets`, each followed by the `.b3` written beside it.
fn with_checksums(assets: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for asset in assets {
        let checksum = write_checksum(asset)?;
        files.extend([asset.clone(), checksum]);
    }
    Ok(files)
}
