/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:22.558011
+ Revised: 	2026/12/23 07:34:38.315108
*/

//! What a release is held to before it is published: the tag names this version, the CHANGELOG has its section,
//! and the folder of files carries every one with a true `.b3` (and, signed, every signature).

use crate::{
    assets::{Trusted, verify_asset},
    files::read_beside,
};
use bounty_board_update::{
    names::{checksum_name, published_files, release_assets},
    signature::hashes::FileHasher,
};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

/// `version` without its pre-release and build parts (`1.0.0-dev.0` is `1.0.0`): what Windows' version fields take.
pub fn numeric_version(version: &str) -> String {
    let end = version.find(['-', '+']).unwrap_or(version.len());
    version[..end].to_owned()
}

/// `Ok` when `tag` is `v` and `version`.
pub fn tag_matches(tag: &str, version: &str) -> Result<(), String> {
    if tag.strip_prefix('v') == Some(version) {
        return Ok(());
    }
    Err(format!(
        "the tag {tag} doesn't match the version in Cargo.toml ({version}): tag v{version}, or bump the version"
    ))
}

/// The section of `changelog` for `version`: the lines under its `## [<version>]` heading, up to the next version's,
/// without the blank lines and the `---` rule around them.
pub fn release_notes(changelog: &str, version: &str) -> Result<String, String> {
    let heading = format!("## [{version}]");
    let mut lines = changelog
        .lines()
        .skip_while(|line| !starts_heading(line, &heading));
    let missing = || format!("CHANGELOG.md has no section for {version}");
    lines.next().ok_or_else(missing)?;
    let section: Vec<&str> = lines.take_while(|line| !line.starts_with("## [")).collect();
    let text = section.join("\n");
    let notes = text.trim().trim_end_matches("---").trim();
    if notes.is_empty() {
        return Err(missing());
    }
    Ok(format!("{notes}\n"))
}

/// Whether `line` is `heading` itself, or it followed by a date (`## [0.19.0] — 2026-11-30`).
fn starts_heading(line: &str, heading: &str) -> bool {
    line.strip_prefix(heading)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
}

/// The files the release build writes for `version`: each asset and its `.b3`.
pub fn built_files(version: &str) -> Vec<String> {
    release_assets(version)
        .into_iter()
        .flat_map(|asset| [checksum_name(&asset), asset])
        .collect()
}

/// How a folder is checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expect {
    /// As the release build left it: the assets and their `.b3`, nothing else.
    Built,
    /// Ready to publish: every file a release carries, each signature checked; other files may be there too.
    Signed,
}

/// Checks `dist` holds what `expect` says for `version`: every file there, each asset's `.b3` true and, signed, each
/// signature made with a key in `trusted`.
pub fn check_dist(
    dist: &Path,
    version: &str,
    expect: Expect,
    trusted: &Trusted<'_>,
) -> Result<String, String> {
    let wanted = match expect {
        Expect::Built => built_files(version),
        Expect::Signed => published_files(version),
    };
    let present = names_in(dist)?;
    let missing: Vec<&String> = wanted
        .iter()
        .filter(|name| !present.contains(*name))
        .collect();
    if !missing.is_empty() {
        return Err(format!("{} lacks {}", dist.display(), joined(missing)));
    }
    if expect == Expect::Built {
        let extra: Vec<&String> = present
            .iter()
            .filter(|name| !wanted.contains(*name))
            .collect();
        if !extra.is_empty() {
            return Err(format!("{} also holds {}", dist.display(), joined(extra)));
        }
    }
    for asset in release_assets(version) {
        let path = dist.join(&asset);
        match expect {
            Expect::Built => checksum_holds(&path)?,
            Expect::Signed => verify_asset(&path, trusted)?,
        }
    }
    Ok(format!(
        "{}: the {} files of Bounty Board {version} are all there and check out",
        dist.display(),
        wanted.len()
    ))
}

fn joined(names: Vec<&String>) -> String {
    names
        .into_iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

/// The file names in `dist`.
fn names_in(dist: &Path) -> Result<BTreeSet<String>, String> {
    let unreadable =
        |error: std::io::Error| format!("{} couldn't be read: {error}", dist.display());
    let mut names = BTreeSet::new();
    for entry in fs::read_dir(dist).map_err(unreadable)? {
        let entry = entry.map_err(unreadable)?;
        names.insert(entry.file_name().to_string_lossy().into_owned());
    }
    Ok(names)
}

/// The `.b3` line for `asset`, as `b3sum` writes it.
pub fn checksum_line(asset: &Path) -> Result<String, String> {
    let name = asset.file_name().unwrap_or_default().to_string_lossy();
    let unreadable =
        |error: std::io::Error| format!("{} couldn't be read: {error}", asset.display());
    let mut hasher = FileHasher::default();
    let mut file = fs::File::open(asset).map_err(unreadable)?;
    std::io::copy(&mut file, &mut hasher).map_err(unreadable)?;
    Ok(format!("{}  {name}\n", hasher.finish().checksum))
}

/// Writes `asset`'s `.b3` beside it; its path.
pub fn write_checksum(asset: &Path) -> Result<PathBuf, String> {
    let line = checksum_line(asset)?;
    let name = asset.file_name().unwrap_or_default().to_string_lossy();
    let path = asset.with_file_name(checksum_name(&name));
    fs::write(&path, line)
        .map_err(|error| format!("{} couldn't be written: {error}", path.display()))?;
    Ok(path)
}

/// `Ok` when the `.b3` beside `asset` is its own.
fn checksum_holds(asset: &Path) -> Result<(), String> {
    let name = asset.file_name().unwrap_or_default().to_string_lossy();
    let written = read_beside(asset, &checksum_name(&name))?;
    if String::from_utf8_lossy(&written) == checksum_line(asset)? {
        return Ok(());
    }
    Err(format!(
        "{}: its {} doesn't match it",
        asset.display(),
        checksum_name(&name)
    ))
}
