/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 18:33:45.514872
+ Revised: 	2026/12/24 19:21:27.442744
*/

//! The update of a copy installed for all users (`C:\Program Files\Bounty Board`): the new version's setup, run as an
//! administrator after one Windows prompt.
//!
//! The app asks while it still runs ([`ask`]), so a "no" leaves it open as it was. The administrator helper
//! ([`hand_over`], started and refusing as `elevated.rs` says) copies the setup beside the uninstaller, where only an
//! administrator can write, proves that copy and starts it; the setup then waits for the app to close. Nothing it
//! writes or deletes is in the user's folder, where a link could lead anywhere: its log is in the install's folder,
//! and the note stays for the opened app to read (`UpdateInstall::updated_by_setup`).
//!
//! It doesn't open the app again either: it runs as whoever answered the prompt, who may be another person. A copy of the
//! app's own program, started without those rights before the app closes ([`REOPEN_FLAG`], [`reopen`]), waits for the
//! setup's log to end and opens it. It is a copy, because a process of the installed program would hold the file the
//! setup replaces.

use super::{
    DETACHED, TARGET, UpdateWorld, clean_env,
    elevated::{DONE, FAILED, Replace, accepted, ask_helper, error, forget, say, stage},
    setup::{SetupJob, silent_arguments, updates_of, write_note},
};
use crate::{installed::APP_SUBFOLDER, process::Launch};
use bounty_board_update::{
    UpdateError, UpdateProblem,
    download::prove_copy,
    install::SETUP_LOG,
    names::{Build, SETUP_KEPT},
};
use std::{
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
    time::Duration,
};

/// What starts a copy of the program that only waits for the setup and opens the app: the program, the setup's log and
/// the closing process follow it.
pub const REOPEN_FLAG: &str = "--reopen-after-setup";
/// What that copy is called, beside the prepared setup; the clean-up of the next start deletes both.
pub const REOPENER: &str = "bounty-board-reopen.exe";
/// How often the setup's log is looked at, for how long at most, and how long a setup may take to begin one.
const LOOK: Duration = Duration::from_millis(500);
const LOOKS: u32 = 1200;
const LOOKS_WITHOUT_LOG: u32 = 60;
/// How Inno Setup ends every log.
const LOG_ENDS: &str = "Log closed.";

/// What the setup is told: the mode the copy has, its folder, and a log there.
pub fn setup_arguments(location: &Path, closing: (Duration, u32)) -> Vec<String> {
    let mut arguments = silent_arguments(location, closing);
    arguments.push("/ALLUSERS".to_owned());
    arguments.push(format!("/LOG={}", location.join(SETUP_LOG).display()));
    arguments
}

/// The app's side: the note written, and `job`'s setup handed to the helper, which Windows asks the user to allow. On
/// an [`UpdateError`] nothing has changed and no note is left.
pub(super) fn ask(
    world: &dyn UpdateWorld,
    program: &Path,
    job: &SetupJob<'_>,
) -> Result<(), UpdateError> {
    let log = job.location.join(SETUP_LOG);
    let note = write_note(
        &updates_of(job.prepared),
        &serde_json::json!({
            "version": job.version, "from": job.old_version, "log": log.display().to_string(), "all_users": true,
        }),
    )?;
    let closing = OsString::from(world.pid().to_string());
    let reopener = job.prepared.with_file_name(REOPENER);
    let started = world
        .copy_file(program, &reopener)
        .map_err(|failure| {
            let detail = format!("copying {}: {failure}", reopener.display());
            error(UpdateProblem::Copy, detail)
        })
        .and_then(|()| ask_helper(world, program, job.prepared, std::slice::from_ref(&closing)))
        .and_then(|()| {
            let arguments = [REOPEN_FLAG.into(), program.into(), log.into(), closing];
            let launch = Launch {
                cwd: job.prepared.parent().map(Path::to_path_buf),
                env: Some(clean_env(Vec::new())),
                ..Launch::new(&reopener, arguments, DETACHED)
            };
            // The setup waits for an app that stays open, and stops: nothing changes.
            world.spawn(&launch).map_err(|failure| {
                let detail = format!("starting {}: {failure}", reopener.display());
                error(UpdateProblem::Start, detail)
            })
        });
    if let Err(failure) = started {
        forget(world, &note);
        forget(world, &reopener);
        return Err(failure);
    }
    tracing::info!(target: TARGET, "the setup of {} started over {} for all users; it waits for this copy to close", job.version, job.location.display());
    Ok(())
}

/// The whole run of the process [`ask`] leaves, on the `arguments` after [`REOPEN_FLAG`]: once the setup has ended its
/// log, the program is opened, whichever version the setup left there. Its exit code.
pub fn reopen(arguments: &[OsString], world: &dyn UpdateWorld) -> u8 {
    let [program, log, closing] = arguments else {
        say(&format!(
            "{REOPEN_FLAG} takes the program, the setup's log and the closing process"
        ));
        return FAILED;
    };
    let Some(closing) = closing.to_str().and_then(|pid| pid.parse().ok()) else {
        say(&format!("{} is no process", closing.display()));
        return FAILED;
    };
    let (program, log) = (Path::new(program), Path::new(log));
    let mut without_log = 0;
    for _ in 0..LOOKS {
        match std::fs::read(log) {
            Ok(text) if String::from_utf8_lossy(&text).contains(LOG_ENDS) => break,
            Ok(_) => {}
            Err(_) => without_log += 1,
        }
        if without_log > LOOKS_WITHOUT_LOG {
            break;
        }
        world.pause(LOOK);
    }
    if !world.wait(closing, Duration::ZERO) {
        // It never closed, so the setup changed nothing and there is nothing to open.
        return DONE;
    }
    let launch = Launch {
        cwd: program.parent().map(Path::to_path_buf),
        env: Some(clean_env(Vec::new())),
        ..Launch::new(program, Vec::<String>::new(), DETACHED)
    };
    match world.spawn(&launch) {
        Ok(()) => DONE,
        Err(failure) => {
            say(&format!("starting {}: {failure}", program.display()));
            FAILED
        }
    }
}

/// The folder an install for all users has its program's folder in.
fn location_of(program: &Path, world: &dyn UpdateWorld) -> Option<PathBuf> {
    let app = program.parent()?;
    let installed = app.file_name() == Some(OsStr::new(APP_SUBFOLDER)) && world.for_all_users(app);
    app.parent().filter(|_| installed).map(Path::to_path_buf)
}

/// The helper's side: `download`, once a copy of it only an administrator can change proves to be a newer release's
/// setup, started over the install `job`'s program is in, to wait for the process `closing`. On an [`UpdateError`]
/// nothing was started and the copy is gone.
pub(super) fn hand_over(
    job: &Replace<'_>,
    (download, closing): (&Path, &OsStr),
    wait: Duration,
    world: &dyn UpdateWorld,
) -> Result<(), UpdateError> {
    let refused = |why: String| error(UpdateProblem::Start, why);
    let closing: u32 = closing
        .to_str()
        .and_then(|pid| pid.parse().ok())
        .ok_or_else(|| refused(format!("{} is no process", closing.display())))?;
    let location = location_of(job.program, world).ok_or_else(|| {
        refused(format!(
            "{} isn't installed for all users",
            job.program.display()
        ))
    })?;
    let (source, version) = accepted(job, download, Build::Setup)?;
    let staged = location.join(SETUP_KEPT);
    let started = stage(source, &staged, world)
        .and_then(|()| prove_copy(job.keys, &version, download, &staged))
        .and_then(|()| start(&location, &staged, (wait, closing), world));
    if started.is_err() {
        forget(world, &staged);
        return started;
    }
    // It runs now, and the app without these rights can't delete it later.
    if let Err(failure) = world.delete_at_restart(&staged) {
        say(&format!(
            "{} stays until the next update: {failure}",
            staged.display()
        ));
    }
    Ok(())
}

fn start(
    location: &Path,
    staged: &Path,
    closing: (Duration, u32),
    world: &dyn UpdateWorld,
) -> Result<(), UpdateError> {
    // An earlier setup's log is never read as this one's.
    forget(world, &location.join(SETUP_LOG));
    let launch = Launch {
        cwd: Some(location.to_path_buf()),
        env: Some(clean_env(Vec::new())),
        ..Launch::new(staged, setup_arguments(location, closing), DETACHED)
    };
    world.spawn(&launch).map_err(|failure| {
        error(
            UpdateProblem::Start,
            format!("starting {}: {failure}", staged.display()),
        )
    })
}
