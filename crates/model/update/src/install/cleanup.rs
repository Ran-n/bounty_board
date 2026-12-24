/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:48.086444
+ Revised: 	2026/12/24 19:21:25.948253
*/

//! What earlier runs left in the updates folder: a version prepared but not installed (ready again), what an
//! update moved aside (deleted), and the record of a failed install (read once): the note of a setup that stopped
//! part-way, or the 0.x helper's.

use super::{
    CLEANUP_THREAD, FailedUpdate, InstallPhase, InstallState, RESULT_FILE, SETUP_LOG, SETUP_NOTE,
    TARGET, UpdateInstall,
};
use crate::{ports::UpdateProblem, version::version_or_none};
use bounty_board_core::python::repr::str_of;
use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
    thread::JoinHandle,
};

/// Windows' error for a deletion only an administrator may do (the old program in a protected folder, which Windows
/// deletes at its next restart), or of a program still running.
const ACCESS_DENIED: i32 = 5;

impl UpdateInstall {
    /// The failed install of the last update, read once (its file is deleted): an installed copy's setup that
    /// stopped part-way ([`SETUP_NOTE`] still there), else what the 0.x helper recorded; `None` when there is none.
    pub fn last_result(&self) -> Option<FailedUpdate> {
        self.unfinished_setup().or_else(|| self.helper_result())
    }

    /// The version a setup run for all users replaced, once that setup has installed the running one; read once (its
    /// note is deleted). Such a setup can't tell the app it opens, and leaves its note (`update/all_users.rs`).
    pub fn updated_by_setup(&self) -> Option<String> {
        let note = self.0.dir.join(SETUP_NOTE);
        let data: Value = serde_json::from_str(&fs::read_to_string(&note).ok()?).ok()?;
        let version = version_or_none(data.get("version")?.as_str()?)?;
        let from = data.get("from")?.as_str()?.to_owned();
        if data.get("all_users") != Some(&Value::Bool(true))
            || self.0.current.as_ref() != Some(&version)
        {
            return None;
        }
        if let Err(error) = fs::remove_file(&note) {
            tracing::warn!(target: TARGET, "could not delete {}: {error}", note.display());
        }
        Some(from)
    }

    /// The setup that left its note: the version it was installing, and its log's path for the user.
    fn unfinished_setup(&self) -> Option<FailedUpdate> {
        let note = self.0.dir.join(SETUP_NOTE);
        let text = match fs::read_to_string(&note) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
            Err(error) => {
                tracing::warn!(target: TARGET, "could not read {}: {error}", note.display());
                String::new()
            }
        };
        if let Err(error) = fs::remove_file(&note) {
            tracing::warn!(target: TARGET, "could not delete {}: {error}", note.display());
        }
        let data: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        let version = data.get("version").map(str_of).unwrap_or_default();
        if version_or_none(&version).is_some() && !self.is_newer(&version) {
            tracing::info!(target: TARGET, "the setup of {version} left its note, but this copy is no older: installed by hand since");
            return None;
        }
        let log = data
            .get("log")
            .and_then(Value::as_str)
            .map_or_else(|| self.0.dir.join(SETUP_LOG), PathBuf::from);
        let last = last_line(&log).unwrap_or_else(|| "it wrote no log".to_owned());
        tracing::warn!(target: TARGET, "the setup of {version} stopped before it finished; its log ({}) ends: {last}", log.display());
        Some(FailedUpdate {
            version,
            problem: UpdateProblem::Setup,
            detail: log.display().to_string(),
        })
    }

    /// What the 0.x helper recorded in [`RESULT_FILE`].
    fn helper_result(&self) -> Option<FailedUpdate> {
        let path = self.0.dir.join(RESULT_FILE);
        let data = match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|error| {
                tracing::warn!(target: TARGET, "could not read {}: {error}", path.display());
                Value::Null
            }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
            Err(error) => {
                tracing::warn!(target: TARGET, "could not read {}: {error}", path.display());
                Value::Null
            }
        };
        if let Err(error) = fs::remove_file(&path)
            && error.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!(target: TARGET, "could not delete {}: {error}", path.display());
        }
        let failed = failed_update(&data);
        let version = if failed.version.is_empty() {
            "?"
        } else {
            &failed.version
        };
        let why = if failed.detail.is_empty() {
            failed.problem.name()
        } else {
            &failed.detail
        };
        tracing::warn!(target: TARGET, "the last update, to {version}, failed: {why}");
        Some(failed)
    }

    /// On a thread of its own: brings what the system says about this copy up to date
    /// ([`UpdateInstaller::settle`](crate::ports::UpdateInstaller::settle)), then deletes what earlier updates
    /// left: what they moved aside, and prepared versions no newer than this one. A failure is logged and tried
    /// again at the next start.
    pub fn clean_up(&self) -> std::io::Result<JoinHandle<()>> {
        let this = self.clone();
        self.start(CLEANUP_THREAD, Box::new(move || this.clean_up_now()))
            .inspect_err(|error| {
                tracing::warn!(target: TARGET, "could not start the clean-up of earlier updates: {error}");
            })
    }

    pub fn clean_up_now(&self) {
        if self.supported() {
            self.0.installer.settle(&self.0.current_version);
        }
        let mut stale = self.0.installer.leftovers();
        // Its own setup, kept for the next start to run (`catch_up`), stays until it has been tried.
        let own = self
            .behind_its_setup()
            .then(|| self.0.dir.join(&self.0.current_version));
        if self.0.dir.is_dir() {
            match listed(&self.0.dir) {
                Ok(paths) => stale.extend(
                    paths
                        .into_iter()
                        .filter(|path| path.is_dir() && self.is_spent(path))
                        .filter(|path| own.as_ref() != Some(path)),
                ),
                Err(error) => {
                    tracing::warn!(target: TARGET, "could not list {}: {error}", self.0.dir.display());
                }
            }
        }
        for path in stale {
            match remove(&path) {
                Ok(()) => {
                    tracing::info!(target: TARGET, "deleted {}, left by an earlier update", path.display())
                }
                Err(error) if error.raw_os_error() == Some(ACCESS_DENIED) => {
                    tracing::info!(target: TARGET, "{} can't be deleted by this user, or is still in use: tried again at the next start", path.display());
                }
                Err(error) => tracing::warn!(
                    target: TARGET,
                    "could not delete {} (tried again at the next start): {error}",
                    path.display()
                ),
            }
        }
    }

    /// Whether a folder is a prepared version no newer than this one; anything not named as a version was not
    /// put there by an update and is left alone.
    fn is_spent(&self, path: &Path) -> bool {
        let name = file_name(path);
        version_or_none(&name).is_some() && !self.is_newer(&name)
    }

    /// A newer version already prepared by an earlier run: ready to install without downloading again.
    pub(super) fn pending(&self) -> Option<InstallState> {
        if !self.supported() || !self.0.dir.is_dir() {
            return None;
        }
        let entries = listed(&self.0.dir)
            .inspect_err(|error| {
                tracing::warn!(target: TARGET, "could not look for a prepared update in {}: {error}", self.0.dir.display());
            })
            .ok()?;
        let mut prepared: Vec<_> = entries
            .into_iter()
            .filter(|folder| self.is_newer(&file_name(folder)))
            .filter_map(|folder| {
                let version = version_or_none(&file_name(&folder))?;
                let program = self.prepared_program(&folder);
                program.is_file().then_some((version, program))
            })
            .collect();
        prepared.sort();
        // The newest that still proves to be the build its release signed; any other is deleted (one that fails
        // its check by `proves`, an older one by `superseded`).
        let mut newest = None;
        for (version, program) in prepared.into_iter().rev() {
            let version = version.to_string();
            if newest.is_some() {
                Self::superseded(&version, &program);
            } else if self.proves(&version, &program).is_ok() {
                newest = Some((version, program));
            }
        }
        let (version, program) = newest?;
        tracing::info!(target: TARGET, "version {version} was prepared by an earlier run and checked again: ready to install");
        let mut ready = InstallState::new(InstallPhase::Ready, version);
        ready.path = Some(program);
        Some(ready)
    }

    /// Deletes the folder of a prepared `program` a newer prepared version replaces: it would never be offered.
    fn superseded(version: &str, program: &Path) {
        // Its folder (`<updates>/<version>`): a prepared program always has one.
        let folder = program.parent().unwrap_or(program);
        match remove(folder) {
            Ok(()) => {
                tracing::info!(target: TARGET, "deleted the prepared version {version}: a newer one is ready")
            }
            Err(error) => tracing::warn!(
                target: TARGET,
                "could not delete {} (tried again at the next start): {error}",
                folder.display()
            ),
        }
    }

    /// Whether the prepared `program` of `version` still proves to be its release's build; one that doesn't is
    /// logged and its folder deleted, so it is never offered or run.
    pub(super) fn proves(
        &self,
        version: &str,
        program: &Path,
    ) -> Result<(), crate::ports::UpdateError> {
        let Err(error) = self.0.downloader.recheck(version, program) else {
            return Ok(());
        };
        tracing::warn!(target: TARGET, "the prepared version {version} failed its check again, deleting it: {error}");
        if let Some(folder) = program.parent()
            && let Err(failure) = remove(folder)
        {
            tracing::warn!(target: TARGET, "could not delete {} (tried again at the next start): {failure}", folder.display());
        }
        Err(error)
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// A folder with what is in it, or a file.
fn remove(path: &Path) -> io::Result<()> {
    if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

/// The record's fields as the Python app read them: any value is text (as Python's `str()` writes it), an unknown problem is a failed copy.
fn failed_update(data: &Value) -> FailedUpdate {
    let text = |name: &str| data.get(name).map(str_of).unwrap_or_default();
    let problem = data
        .get("problem")
        .and_then(Value::as_str)
        .and_then(UpdateProblem::named)
        .unwrap_or(UpdateProblem::Copy);
    FailedUpdate {
        version: text("version"),
        problem,
        detail: text("detail"),
    }
}

/// The last line of the log at `path` with something on it.
fn last_line(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    text.lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .map(str::to_owned)
}

/// The paths in `dir`; an entry that can't be read fails the whole listing, as it does in Python (never skipped
/// unseen).
fn listed(dir: &Path) -> io::Result<Vec<PathBuf>> {
    fs::read_dir(dir)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect()
}
