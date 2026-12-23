/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:54.320971
+ Revised: 	2026/12/22 15:48:38.462305
*/

//! [`UpdateInstaller`] for this app's release build: the one-program swap of the program that is running, whatever
//! it is called (`bounty-board.exe` installed, `bounty-board-<version>-windows-x86_64-portable.exe` as downloaded).

use super::{
    DETACHED, TARGET, UpdateWorld, can_write,
    finish::{move_aside, restore},
    new_version_env, previous_of,
};
use crate::{
    packaged::{EXECUTABLE, PYTHON_LAUNCHER, Packaged},
    process::Launch,
};
use bounty_board_update::{UpdateError, UpdateInstaller, UpdateProblem};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// Replaces the release build's program with a new version's and starts it.
pub struct WindowsUpdateInstaller {
    packaged: Packaged,
    world: Arc<dyn UpdateWorld>,
}

impl WindowsUpdateInstaller {
    pub fn new(packaged: Packaged, world: Arc<dyn UpdateWorld>) -> Self {
        Self { packaged, world }
    }

    /// The program an update in `target` replaces: the running one when it is in `target`, else the folder's
    /// `bounty-board.exe`.
    fn program_in(&self, target: &Path) -> PathBuf {
        self.packaged
            .host_executable()
            .filter(|program| program.parent() == Some(target))
            .unwrap_or_else(|| target.join(EXECUTABLE))
    }
}

/// Whether `folder` holds what a 0.x copy's swap moved aside: its `bounty-board.exe` with the Flet build's
/// `data\flutter_assets` or the bridge's `pythonw.exe`. Anything else beside the app folder named `<folder>.previous`
/// is not this app's, and is never deleted.
fn is_old_app_folder(folder: &Path) -> bool {
    folder.join(EXECUTABLE).is_file()
        && (folder.join("data").join("flutter_assets").is_dir()
            || folder.join(PYTHON_LAUNCHER).is_file())
}

/// The version a prepared program is: the name of its folder (`updates/<version>/bounty-board.exe`).
fn version_of(prepared: &Path) -> String {
    let folder = prepared
        .parent()
        .and_then(Path::file_name)
        .unwrap_or_default();
    folder.to_string_lossy().into_owned()
}

impl UpdateInstaller for WindowsUpdateInstaller {
    fn app_folder(&self) -> Option<PathBuf> {
        self.packaged.app_folder()
    }

    fn can_write(&self, folder: &Path) -> bool {
        can_write(folder)
    }

    /// What the last updates moved aside: this app's old program, and a 0.x copy's old folder (only when it
    /// holds a 0.x copy: a portable copy's folder may have a stranger's `<folder>.previous` beside it).
    fn leftovers(&self) -> Vec<PathBuf> {
        let Some(app) = self.app_folder() else {
            return Vec::new();
        };
        let program = previous_of(&self.program_in(&app));
        let folder = previous_of(&app);
        let mut found: Vec<PathBuf> = [program]
            .into_iter()
            .filter(|path| path.is_file())
            .collect();
        if is_old_app_folder(&folder) {
            found.push(folder);
        } else if folder.exists() {
            tracing::info!(target: TARGET, "{} holds no earlier version of the app: left alone", folder.display());
        }
        found
    }

    /// Brings the installed-app record to `version` when this is the installer's copy and it names another one.
    fn settle(&self, version: &str) {
        if let Some(app) = self.app_folder() {
            self.world.refresh(&app, version);
        }
    }

    fn start(&self, prepared: &Path, target: &Path, old_version: &str) -> Result<(), UpdateError> {
        let world = self.world.as_ref();
        let program = self.program_in(target);
        let previous = previous_of(&program);
        if previous.exists() {
            tracing::info!(target: TARGET, "removing {} left from an earlier update", previous.display());
            world.remove(&previous).map_err(|error| {
                UpdateError::new(
                    UpdateProblem::Busy,
                    format!("removing {}: {error}", previous.display()),
                )
            })?;
        }
        move_aside(world, &program, &previous)?;
        if let Err(error) = world.copy_file(prepared, &program) {
            restore(world, &program, &previous);
            let detail = format!(
                "copying {} to {}: {error}",
                prepared.display(),
                program.display()
            );
            return Err(UpdateError::new(UpdateProblem::Copy, detail));
        }
        let launch = Launch {
            cwd: Some(target.to_path_buf()),
            env: Some(new_version_env(old_version, Some(world.pid()))),
            ..Launch::new(&program, Vec::<String>::new(), DETACHED)
        };
        if let Err(error) = world.spawn(&launch) {
            tracing::error!(target: TARGET, "could not start the new version {}: {error}", program.display());
            restore(world, &program, &previous);
            return Err(UpdateError::new(
                UpdateProblem::Start,
                format!("starting {}: {error}", program.display()),
            ));
        }
        // Only once the new version runs: a start that failed leaves the record naming the old one.
        world.record(target, &version_of(prepared));
        tracing::info!(target: TARGET, "the new version is in {} and started (waiting for process {})", target.display(), world.pid());
        Ok(())
    }
}
