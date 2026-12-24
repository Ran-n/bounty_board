/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 08:09:27.823349
+ Revised: 	2026/12/24 19:21:28.254864
*/

//! An installed copy's update: the release's setup, run without a window as the app closes, so the copy ends as a
//! fresh install of the new version leaves it (program, shortcuts, uninstaller, Installed apps entry).
//!
//! Before it starts, a note ([`SETUP_NOTE`]) goes in the updates folder; the setup deletes it once it has
//! finished, so a note still there at the next start says it stopped part-way (`UpdateInstall::last_result`). The
//! setup waits for this copy's running mark and then its process to go ([`SETUP_WAIT`] at most, then it stops before
//! changing anything), moves the old program aside, and opens the app again when it ends, finished or not:
//! `installer/bounty-board.iss`, `[Code]`. A copy installed for all users goes through `all_users.rs`. The portable copy's swap is in `installer.rs`.

use super::{DETACHED, TARGET, UpdateWorld, clean_env, new_version_env};
use crate::process::Launch;
use bounty_board_update::{
    Reopen, UpdateError, UpdateProblem,
    install::{SETUP_LOG, SETUP_NOTE},
};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

/// How long the setup waits for the closing copy to end before it stops, changing nothing: longer than the shutdown
/// steps' own limits put together (about 90 s when every one of them hangs), so a slow quit still gets its update.
pub const SETUP_WAIT: Duration = Duration::from_secs(120);

/// What the setup is told: no window and no question, the install's own folder (without the `\` the record ends it
/// with: Inno Setup reads its command line by its own rules, and a quoted folder ending in one isn't sure to survive
/// them), its log and note in the updates folder, how long to wait for the closing copy and which process that is, and
/// to open the app again when it ends, in its window or in the tray.
pub fn setup_arguments(
    location: &Path,
    updates: &Path,
    (wait, pid): (Duration, u32),
    reopen: Reopen,
) -> Vec<String> {
    let mut arguments = silent_arguments(location, (wait, pid));
    arguments.extend([
        // The mode the copy has: the setup installs for all users unless told.
        "/CURRENTUSER".to_owned(),
        format!("/LOG={}", updates.join(SETUP_LOG).display()),
        format!("/NOTE={}", updates.join(SETUP_NOTE).display()),
        match reopen {
            Reopen::Window => "/REOPEN=1",
            Reopen::Tray => "/REOPEN=tray",
        }
        .to_owned(),
    ]);
    arguments
}

/// What every update's setup is told, whoever it installs for: to ask nothing, where the copy is and what to wait for.
pub(super) fn silent_arguments(location: &Path, (wait, pid): (Duration, u32)) -> Vec<String> {
    let folder = location.display().to_string();
    vec![
        "/VERYSILENT".to_owned(),
        "/SUPPRESSMSGBOXES".to_owned(),
        "/NORESTART".to_owned(),
        format!("/DIR={}", folder.trim_end_matches(['\\', '/'])),
        format!("/WAITFORAPP={}", wait.as_secs()),
        format!("/WAITPID={pid}"),
    ]
}

/// The updates folder a prepared setup is in: `<updates>/<version>/bounty-board-setup.exe`.
pub(super) fn updates_of(prepared: &Path) -> PathBuf {
    prepared
        .parent()
        .and_then(Path::parent)
        .map_or_else(PathBuf::new, Path::to_path_buf)
}

/// Writes the note a setup's start leaves in `updates`: at least the version being installed and the one it replaces.
/// Where it is.
pub(super) fn write_note(updates: &Path, said: &serde_json::Value) -> Result<PathBuf, UpdateError> {
    let note = updates.join(SETUP_NOTE);
    std::fs::write(&note, said.to_string()).map_err(|error| {
        UpdateError::new(
            UpdateProblem::Disk,
            format!("writing {}: {error}", note.display()),
        )
    })?;
    Ok(note)
}

/// Writes the note and starts the `prepared` setup of `version` over the install in `location`, to finish once
/// this process has quit; [`UpdateError`] (no note left, nothing changed) when it can't start.
pub fn run_setup(world: &dyn UpdateWorld, job: &SetupJob<'_>) -> Result<(), UpdateError> {
    let updates = updates_of(job.prepared);
    let note_file = write_note(
        &updates,
        &serde_json::json!({ "version": job.version, "from": job.old_version }),
    )?;
    let mut arguments =
        setup_arguments(job.location, &updates, (job.wait, world.pid()), job.reopen);
    if !clear_log(&updates.join(SETUP_LOG)) {
        arguments.retain(|argument| !argument.starts_with("/LOG="));
    }
    let launch = Launch {
        cwd: Some(updates.clone()),
        // The same version again is no update for the reopened app to tell of.
        env: Some(if job.old_version == job.version {
            clean_env(Vec::new())
        } else {
            new_version_env(job.old_version, None)
        }),
        ..Launch::new(job.prepared, arguments, DETACHED)
    };
    if let Err(error) = world.spawn(&launch) {
        tracing::error!(target: TARGET, "could not start the setup {}: {error}", job.prepared.display());
        if let Err(failure) = std::fs::remove_file(&note_file) {
            tracing::warn!(target: TARGET, "could not delete {}: {failure}", note_file.display());
        }
        return Err(UpdateError::new(
            UpdateProblem::Start,
            format!("starting {}: {error}", job.prepared.display()),
        ));
    }
    tracing::info!(target: TARGET, "the setup of {} started over {}; it waits for this copy to close", job.version, job.location.display());
    Ok(())
}

/// Deletes an earlier setup's log, so it is never read as this one's; whether the setup can write its own. One that
/// can't open its log stops before anything of ours runs, and the app would never come back.
fn clear_log(log: &Path) -> bool {
    match std::fs::remove_file(log) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            tracing::warn!(target: TARGET, "could not delete {}, so the setup writes no log: {error}", log.display());
            false
        }
        _ => true,
    }
}

/// One setup to run.
pub struct SetupJob<'a> {
    /// The prepared, proven setup.
    pub prepared: &'a Path,
    /// The install's folder (the record's `InstallLocation`).
    pub location: &'a Path,
    pub version: &'a str,
    pub old_version: &'a str,
    /// How long the setup waits for this copy to close ([`SETUP_WAIT`]).
    pub wait: Duration,
    /// How the app opens again when the setup ends.
    pub reopen: Reopen,
}
