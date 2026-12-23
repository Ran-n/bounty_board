/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:54.186104
+ Revised: 	2026/12/22 15:48:38.500496
*/

//! The 0.x update helper's work, which the bridge zip's program does: replace the app folder with the new
//! version's once the old app has quit, then start it; on any failure put the old folder back, record why in
//! `updates/result.json` and start the old version, so the user is never left without a working app.

use super::{
    DETACHED, MOVE_PAUSE, MOVE_TRIES, TARGET, UpdateWorld, WAIT, in_use, new_version_env,
    previous_of,
};
use crate::{packaged::EXECUTABLE, process::Launch};
use bounty_board_update::{UpdateError, UpdateProblem};
use std::{
    io,
    path::{Path, PathBuf},
};

/// One update for the helper to finish.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinishJob {
    /// The app folder to replace.
    pub target: PathBuf,
    /// The new version's unpacked folder (`updates/<version>/app`).
    pub new: PathBuf,
    /// The version being replaced.
    pub old_version: String,
    /// The old app's process, which must have quit first.
    pub pid: u32,
    /// Where a failure is recorded for the next start (`updates/result.json`).
    pub result_file: PathBuf,
}

impl FinishJob {
    /// The version being installed: the name of the folder above the new one.
    fn version(&self) -> String {
        let folder = self
            .new
            .parent()
            .and_then(Path::file_name)
            .unwrap_or_default();
        folder.to_string_lossy().into_owned()
    }
}

fn busy(detail: String) -> UpdateError {
    UpdateError::new(UpdateProblem::Busy, detail)
}

/// Does `job`; the helper's exit code (0 when the new version started).
pub fn finish(job: &FinishJob, world: &dyn UpdateWorld) -> i32 {
    let version = job.version();
    tracing::info!(target: TARGET, "updating {} from {} to {version}", job.target.display(), job.old_version);
    let previous = previous_of(&job.target);
    let mut moved = false;
    match swap(job, world, &previous, &mut moved) {
        Ok(()) => {
            tracing::info!(target: TARGET, "updated to {version}; started {}", job.target.join(EXECUTABLE).display());
            0
        }
        Err(error) => {
            tracing::error!(target: TARGET, "the update to {version} failed: {error}");
            let runnable = if moved {
                restore(world, &job.target, &previous)
            } else {
                job.target.clone()
            };
            write_result(&job.result_file, &version, &error);
            let old = Launch {
                cwd: Some(runnable.clone()),
                env: Some(super::clean_env(Vec::new())),
                ..Launch::new(runnable.join(EXECUTABLE), Vec::<String>::new(), DETACHED)
            };
            if let Err(again) = world.spawn(&old) {
                tracing::error!(target: TARGET, "could not start the old version from {} either: {again}", runnable.display());
            }
            1
        }
    }
}

/// The swap itself: `moved` says whether the old folder was moved aside, so a failure knows to put it back.
fn swap(
    job: &FinishJob,
    world: &dyn UpdateWorld,
    previous: &Path,
    moved: &mut bool,
) -> Result<(), UpdateError> {
    if !world.wait(job.pid, WAIT) {
        return Err(busy(format!(
            "process {} still running after {} s",
            job.pid,
            WAIT.as_secs()
        )));
    }
    if previous.exists() {
        tracing::info!(target: TARGET, "removing {} left from an earlier update", previous.display());
        world
            .remove(previous)
            .map_err(|error| busy(format!("removing {}: {error}", previous.display())))?;
    }
    move_aside(world, &job.target, previous)?;
    *moved = true;
    world.copy_tree(&job.new, &job.target).map_err(|error| {
        let detail = format!(
            "copying {} to {}: {error}",
            job.new.display(),
            job.target.display()
        );
        UpdateError::new(UpdateProblem::Copy, detail)
    })?;
    let launch = Launch {
        cwd: Some(job.target.clone()),
        env: Some(new_version_env(&job.old_version, None)),
        ..Launch::new(job.target.join(EXECUTABLE), Vec::<String>::new(), DETACHED)
    };
    world
        .spawn(&launch)
        .map_err(|error| busy(format!("starting {}: {error}", launch.program.display())))?;
    // Only once the new version runs: a start that failed puts the old folder back, and the record keeps its version.
    world.record(&job.target, &job.version());
    Ok(())
}

/// Moves `target` to `previous`, trying again while Windows still holds it.
pub(super) fn move_aside(
    world: &dyn UpdateWorld,
    target: &Path,
    previous: &Path,
) -> Result<(), UpdateError> {
    for attempt in 1..MOVE_TRIES {
        match world.rename(target, previous) {
            Ok(()) => return Ok(()),
            Err(error) if in_use(&error) => {
                tracing::info!(target: TARGET, "{} is still in use (try {attempt} of {MOVE_TRIES}): {error}", target.display());
                world.pause(MOVE_PAUSE);
            }
            Err(error) => return Err(busy(format!("moving {} aside: {error}", target.display()))),
        }
    }
    world
        .rename(target, previous)
        .map_err(|error| busy(format!("moving {} aside: {error}", target.display())))
}

/// Puts the old version back where it was; where it can be started from now.
pub(super) fn restore(world: &dyn UpdateWorld, target: &Path, previous: &Path) -> PathBuf {
    let put_back = || -> io::Result<()> {
        if target.exists() {
            world.remove(target)?;
        }
        world.rename(previous, target)
    };
    if let Err(error) = put_back() {
        tracing::error!(target: TARGET, "could not put the old version back from {}: {error}", previous.display());
        return previous.to_path_buf();
    }
    tracing::info!(target: TARGET, "the old version is back in {}", target.display());
    target.to_path_buf()
}

/// Records the failed update for the next start to tell the user (`UpdateInstall::last_result`).
fn write_result(result_file: &Path, version: &str, error: &UpdateError) {
    let payload = serde_json::json!({
        "ok": false,
        "version": version,
        "problem": error.problem.name(),
        "detail": error.to_string(),
    });
    let written = result_file
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(result_file, payload.to_string()));
    if let Err(failure) = written {
        tracing::error!(target: TARGET, "could not record the failed update in {}: {failure}", result_file.display());
    }
}
