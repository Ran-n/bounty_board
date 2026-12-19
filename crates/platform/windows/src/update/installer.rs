/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:54.320971
+ Revised: 	2026/12/15 20:49:54.320971
*/

//! [`UpdateInstaller`] for this app's release build: the one-program swap.

use super::{
    DETACHED, TARGET, UpdateWorld, can_write,
    finish::{move_aside, restore},
    new_version_env, previous_of,
};
use crate::{
    packaged::{EXECUTABLE, Packaged},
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

    /// What the last updates moved aside: this app's old program, and a 0.x copy's old folder.
    fn leftovers(&self) -> Vec<PathBuf> {
        let Some(app) = self.app_folder() else {
            return Vec::new();
        };
        [previous_of(&app.join(EXECUTABLE)), previous_of(&app)]
            .into_iter()
            .filter(|path| path.exists())
            .collect()
    }

    fn start(&self, prepared: &Path, target: &Path, old_version: &str) -> Result<(), UpdateError> {
        let world = self.world.as_ref();
        let program = target.join(EXECUTABLE);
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
        world.record(target, &version_of(prepared));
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
        tracing::info!(target: TARGET, "the new version is in {} and started (waiting for process {})", target.display(), world.pid());
        Ok(())
    }
}
