/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:54.320971
+ Revised: 	2026/12/24 19:21:27.718632
*/

//! [`UpdateInstaller`] for this app's release build: for a portable copy, the one-program swap of the program that
//! is running, whatever it is called (`bounty-board-<version>-windows-x86_64-portable.exe` as downloaded); for the
//! copy the installer put in place, the new version's setup, run as the app closes (`setup.rs`).

use super::{
    DETACHED, TARGET, UpdateWorld, access, all_users,
    elevated::replace_elevated,
    finish::{move_aside, restore},
    new_version_env, previous_of,
    setup::{SETUP_WAIT, SetupJob, run_setup},
};
use crate::{
    installed::Install,
    packaged::{EXECUTABLE, PYTHON_LAUNCHER, Packaged},
    process::Launch,
};
use bounty_board_update::{
    FolderAccess, Reopen, UpdateError, UpdateInstaller, UpdateProblem, names::Build,
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

/// Replaces the release build's program with a new version's and starts it.
pub struct WindowsUpdateInstaller {
    packaged: Packaged,
    world: Arc<dyn UpdateWorld>,
    /// Where and for whom the installer put this copy (`installed::found`): it takes the setup.
    install: Option<Install>,
    setup_wait: Duration,
}

impl WindowsUpdateInstaller {
    /// A portable copy's installer.
    pub fn new(packaged: Packaged, world: Arc<dyn UpdateWorld>) -> Self {
        Self {
            packaged,
            world,
            install: None,
            setup_wait: SETUP_WAIT,
        }
    }

    /// The same for the copy the installer put in place (none: a portable copy), which updates through the new
    /// version's setup.
    pub fn with_install(mut self, install: Option<Install>) -> Self {
        self.install = install;
        self
    }

    /// The same, its setup waiting `wait` rather than [`SETUP_WAIT`] for this copy to close (tests).
    pub fn with_setup_wait(mut self, wait: Duration) -> Self {
        self.setup_wait = wait;
        self
    }

    /// A portable copy's update: the `prepared` program swapped in for the one in `target`, and started.
    fn swap(&self, prepared: &Path, target: &Path, old_version: &str) -> Result<(), UpdateError> {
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

    /// The same in a folder only an administrator can write, through one Windows prompt.
    fn swap_elevated(
        &self,
        prepared: &Path,
        target: &Path,
        old_version: &str,
    ) -> Result<(), UpdateError> {
        let world = self.world.as_ref();
        replace_elevated(world, &self.program_in(target), prepared, old_version)?;
        // The record is this user's own, which the helper may not see: it may run as another account.
        world.record(target, &version_of(prepared));
        tracing::info!(target: TARGET, "the new version is in {} and started (waiting for process {})", target.display(), world.pid());
        Ok(())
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

    fn build(&self) -> Build {
        if self.install.is_some() {
            Build::Setup
        } else {
            Build::Portable
        }
    }

    fn access(&self, folder: &Path) -> FolderAccess {
        access(folder)
    }

    /// What the last updates moved aside: this app's old program, by its own swap or by the setup, and a 0.x copy's old folder (only when it
    /// holds a 0.x copy: a portable copy's folder may have a stranger's `<folder>.previous` beside it).
    fn leftovers(&self) -> Vec<PathBuf> {
        let Some(app) = self.app_folder() else {
            return Vec::new();
        };
        let program = previous_of(&self.program_in(&app));
        // The setup keeps the old program beside the uninstaller (`bounty-board.iss`, PrepareToInstall).
        let kept_by_setup = self
            .install
            .as_ref()
            .map(|install| previous_of(&install.location.join(EXECUTABLE)));
        let folder = previous_of(&app);
        let mut found: Vec<PathBuf> = std::iter::once(program)
            .chain(kept_by_setup)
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
        if Build::of_kept(prepared) == Build::Portable {
            // Looked at again: a version prepared by an earlier run never went through the first look.
            return if access(target) == FolderAccess::NeedsAdmin {
                self.swap_elevated(prepared, target, old_version)
            } else {
                self.swap(prepared, target, old_version)
            };
        }
        // A setup swapped in as if it were the program would open the installer at every start.
        let install = self.install.as_ref().ok_or_else(|| {
            UpdateError::new(
                UpdateProblem::Start,
                format!(
                    "{} is a setup, and this copy isn't installed",
                    prepared.display()
                ),
            )
        })?;
        let job = SetupJob {
            prepared,
            location: &install.location,
            version: &version_of(prepared),
            old_version,
            wait: self.setup_wait,
            reopen: Reopen::Window,
        };
        if install.all_users {
            return all_users::ask(self.world.as_ref(), &self.program_in(target), &job);
        }
        run_setup(self.world.as_ref(), &job)
    }

    fn swapped(&self, version: &str) -> bool {
        // Only its setup, run as an administrator, ever changes a copy for all users.
        self.install
            .as_ref()
            .is_none_or(|install| !install.all_users)
            && self
                .app_folder()
                .is_some_and(|app| self.world.swapped(&app, version))
    }

    fn catch_up(&self, setup: &Path, version: &str, reopen: Reopen) -> Result<(), UpdateError> {
        let install = self
            .install
            .as_ref()
            .filter(|install| !install.all_users)
            .ok_or_else(|| {
                UpdateError::new(
                    UpdateProblem::Start,
                    "this copy isn't installed for this user",
                )
            })?;
        let job = SetupJob {
            prepared: setup,
            location: &install.location,
            version,
            old_version: version,
            wait: self.setup_wait,
            reopen,
        };
        run_setup(self.world.as_ref(), &job)
    }
}
