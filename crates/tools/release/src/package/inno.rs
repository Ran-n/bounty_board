/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:22.960236
+ Revised: 	2026/12/21 14:32:22.960236
*/

//! Inno Setup's command-line compiler: where it is, and how the installer is compiled with this build's values.

use super::checks::numeric_version;
use bounty_board_update::names::{TARGET, installer_name};
use std::path::{Path, PathBuf};

pub const ISCC: &str = "ISCC.exe";
pub const INNO_FOLDER: &str = "Inno Setup 6";
/// The variables naming where Inno Setup installs itself: `Programs` under the first (for one user), straight under
/// the others.
pub const INNO_HOMES: [&str; 3] = ["LOCALAPPDATA", "ProgramFiles(x86)", "ProgramFiles"];
/// What to do when there is none.
pub const GET_IT: &str = "install Inno Setup 6 (winget install JRSoftware.InnoSetup)";

/// Inno Setup's compiler: `which` finds it on the `PATH`, else where its own installer puts it under the folders
/// `env` names.
pub fn inno_compiler(
    env: &dyn Fn(&str) -> Option<String>,
    which: &dyn Fn(&str) -> Option<PathBuf>,
) -> Result<PathBuf, String> {
    if let Some(found) = which(ISCC) {
        return Ok(found);
    }
    INNO_HOMES
        .iter()
        .filter_map(|name| {
            let home = PathBuf::from(env(name)?);
            let folder = if *name == "LOCALAPPDATA" {
                home.join("Programs")
            } else {
                home
            };
            Some(folder.join(INNO_FOLDER).join(ISCC))
        })
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| format!("{ISCC} not found: {GET_IT}"))
}

/// The file `name` in a folder of `path` (a `PATH` value), if there is one.
pub fn on_path(name: &str, path: Option<&str>) -> Option<PathBuf> {
    std::env::split_paths(path?)
        .map(|folder| folder.join(name))
        .find(|candidate| candidate.is_file())
}

/// The compiler as this process's environment finds it.
pub fn system_compiler() -> Result<PathBuf, String> {
    let path = std::env::var("PATH").ok();
    inno_compiler(&|name| std::env::var(name).ok(), &|name| {
        on_path(name, path.as_deref())
    })
}

/// What the installer is compiled from.
#[derive(Debug, Clone)]
pub struct Installer<'a> {
    /// The checkout's `installer/bounty-board.iss`.
    pub script: &'a Path,
    /// The release program, installed as `bounty-board.exe`.
    pub binary: &'a Path,
    pub icon: &'a Path,
    /// Where the setup is written.
    pub dist: &'a Path,
    pub version: &'a str,
}

impl Installer<'_> {
    /// The setup's file name: `bounty-board-asset-name --setup`'s.
    pub fn setup_name(&self) -> String {
        installer_name(self.version, TARGET)
    }

    /// The compiler's arguments: quiet (errors still print), this build's values, the output folder, the script.
    /// Windows' version fields take numbers only, so the version without its pre-release part goes there.
    pub fn arguments(&self) -> Vec<String> {
        let shown = |path: &Path| path.display().to_string();
        let name = self.setup_name();
        let stem = name.strip_suffix(".exe").unwrap_or(&name);
        vec![
            "/Q".to_owned(),
            format!("/DAppVersion={}", self.version),
            format!("/DAppNumericVersion={}", numeric_version(self.version)),
            format!("/DAppBinary={}", shown(self.binary)),
            format!("/DIconFile={}", shown(self.icon)),
            format!("/DOutputName={stem}"),
            format!("/O{}", shown(self.dist)),
            shown(self.script),
        ]
    }
}
