/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 17:10:45.513397
+ Revised: 	2026/12/24 19:21:27.519402
*/

//! Replacing the program in a folder only an administrator can write (`C:\Program Files\…`): the app runs its own
//! program again with administrator rights ([`replace_elevated`]), Windows asking the user once, and that copy
//! ([`run`], [`replace`]) does the swap and nothing else. For a copy installed for all users it starts the new version's
//! setup instead (`all_users.rs`), under the same checks.
//!
//! The helper trusts nothing it is given, since any program of the user's may start it. The program it replaces is its
//! own file. The download must be a plain file named as the app keeps one, directly in a folder that isn't a link and
//! is named after a version newer than this one. It is copied beside the program first, where only an administrator can
//! write, and that copy is what must prove to be the build a release key signed as that version's (`prove_copy`):
//! the user's own file could change after a check. It never starts the new version, which would then run as an
//! administrator: the app does, once the helper has ended.
//!
//! It answers with its exit code ([`DONE`], [`FAILED`]; never 2, a command line's usual code for wrong arguments), and
//! says why it failed in [`REASON`] beside the download, which the app reads, words for the user and deletes. It has no
//! window, log file or lock: it may run as another account.

use super::{
    DETACHED, TARGET, UpdateWorld,
    all_users::hand_over,
    finish::{move_aside, restore},
    new_version_env, previous_of,
    setup::SETUP_WAIT,
};
use crate::process::Launch;
use bounty_board_update::{
    UpdateError, UpdateProblem,
    download::{MAX_DOWNLOAD, MAX_SMALL_BYTES, prove_copy},
    names::Build,
    version_or_none,
};
use std::{
    ffi::OsString,
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

/// What the app starts its own program with, followed by the prepared download.
pub const REPLACE_FLAG: &str = "--replace-installed";
/// The program was replaced.
pub const DONE: u8 = 0;
/// Nothing was replaced (or the old program was put back): [`REASON`] says why.
pub const FAILED: u8 = 1;
/// What the note beside the download adds to its name: `bounty-board.exe.reason`.
pub const REASON: &str = ".reason";
/// What the checked copy is called beside the program until it takes its place.
pub const STAGED: &str = ".new";

/// Windows' answer when the user says no to its prompt (`ERROR_CANCELLED`).
const PROMPT_REFUSED: i32 = 1223;

/// `path` with `suffix` added to its name.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

pub(super) fn error(problem: UpdateProblem, detail: impl Into<String>) -> UpdateError {
    UpdateError::new(problem, detail)
}

/// The app's side: the `prepared` program swapped in for `program` by the helper, which Windows asks the user to allow,
/// then started without those rights. On an [`UpdateError`] the old version is still in place, but for
/// [`UpdateProblem::Reopen`].
pub(super) fn replace_elevated(
    world: &dyn UpdateWorld,
    program: &Path,
    prepared: &Path,
    old_version: &str,
) -> Result<(), UpdateError> {
    ask_helper(world, program, prepared, &[])?;
    let launch = Launch {
        cwd: program.parent().map(Path::to_path_buf),
        env: Some(new_version_env(old_version, Some(world.pid()))),
        ..Launch::new(program, Vec::<String>::new(), DETACHED)
    };
    world.spawn(&launch).map_err(|failure| {
        error(
            UpdateProblem::Reopen,
            format!("starting {}: {failure}", program.display()),
        )
    })
}

/// Has `program` run as an administrator, once the user allows it, on the `prepared` download and what follows it
/// (`more`), and waits for it; an [`UpdateError`] says why it did nothing.
pub(super) fn ask_helper(
    world: &dyn UpdateWorld,
    program: &Path,
    prepared: &Path,
    more: &[OsString],
) -> Result<(), UpdateError> {
    let note = with_suffix(prepared, REASON);
    // An earlier run's: the helper writes a new file or none.
    forget(world, &note);
    tracing::info!(target: TARGET, "asking Windows for administrator rights to replace {}", program.display());
    let mut arguments = vec![OsString::from(REPLACE_FLAG), prepared.into()];
    arguments.extend_from_slice(more);
    let code = world.elevate(program, &arguments).map_err(|failure| {
        let problem = UpdateProblem::NoPermission;
        if failure.raw_os_error() == Some(PROMPT_REFUSED) {
            error(problem, "the user said no to the administrator prompt")
        } else {
            error(problem, format!("no administrator rights: {failure}"))
        }
    })?;
    if code != u32::from(DONE) {
        let why = reason_in(&note);
        forget(world, &note);
        return Err(why.unwrap_or_else(|| {
            error(
                UpdateProblem::Copy,
                format!("the administrator helper ended with code {code} and no reason"),
            )
        }));
    }
    Ok(())
}

/// Deletes the note at `path`, if there is one.
pub(super) fn forget(world: &dyn UpdateWorld, path: &Path) {
    match world.remove(path) {
        Err(failure) if failure.kind() != io::ErrorKind::NotFound => {
            tracing::warn!(target: TARGET, "could not delete {}: {failure}", path.display());
        }
        _ => {}
    }
}

/// What the helper wrote in `note`: a problem's name, a space and its detail. Anything else is no reason, and it is
/// read no further than a note goes.
fn reason_in(note: &Path) -> Option<UpdateError> {
    let mut text = Vec::new();
    File::open(note)
        .and_then(|file| file.take(MAX_SMALL_BYTES).read_to_end(&mut text))
        .inspect_err(|failure| {
            tracing::warn!(target: TARGET, "could not read {}: {failure}", note.display());
        })
        .ok()?;
    let text = String::from_utf8_lossy(&text);
    let (name, detail) = text.split_once(' ')?;
    Some(error(UpdateProblem::named(name)?, detail.trim()))
}

/// What the helper works on.
pub struct Replace<'a> {
    /// The program to replace: the helper's own file.
    pub program: &'a Path,
    /// The version it is.
    pub running: &'a str,
    /// The public keys a release may be signed with, in hex.
    pub keys: &'a [String],
}

/// The helper's whole run on the `arguments` after [`REPLACE_FLAG`]: its exit code.
pub fn run(job: &Replace<'_>, arguments: &[OsString], world: &dyn UpdateWorld) -> u8 {
    let (download, closing) = match arguments {
        [download] => (Path::new(download), None),
        [setup, closing] => (Path::new(setup), Some(closing)),
        _ => {
            say(&format!(
                "{REPLACE_FLAG} takes one download, and the closing process after a setup"
            ));
            return FAILED;
        }
    };
    let done = match closing {
        None => replace(job, download, world),
        Some(closing) => hand_over(job, (download, closing), SETUP_WAIT, world),
    };
    match done {
        Ok(()) => DONE,
        Err(failure) => {
            say(&failure.to_string());
            // Beside anything else this process would be writing wherever its caller likes.
            let build = closing.map_or(Build::Portable, |_| Build::Setup);
            if !named_as_download(download, build) {
                return FAILED;
            }
            if let Err(unwritten) = write_reason(&with_suffix(download, REASON), &failure) {
                say(&format!("the reason could not be written: {unwritten}"));
            }
            FAILED
        }
    }
}

/// The helper's only log: the terminal it was started from, when there is one.
pub(super) fn say(text: &str) {
    tracing::error!(target: TARGET, "{text}");
    // Nobody reads it when the app started the helper: the exit code and the note say it.
    let _unread = writeln!(io::stderr(), "{text}");
}

/// Writes why it failed as a new file. One already there, a link included, is never written through: the folder is the
/// user's, and this process may write anywhere.
fn write_reason(note: &Path, failure: &UpdateError) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    unfollowed(&mut options)
        .open(note)?
        .write_all(format!("{} {}", failure.problem.name(), failure.detail).as_bytes())
}

/// The options set to open a link itself, never what it points at.
fn unfollowed(options: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    options
}

/// Whether `metadata` is a link's or another reparse point's.
fn is_link(metadata: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    metadata.file_type().is_symlink()
}

/// Replaces `job`'s program with `download`, once a copy of it only an administrator can change proves to be a newer
/// release's build. On an [`UpdateError`] the old program is in its place and the copy is gone.
pub fn replace(
    job: &Replace<'_>,
    download: &Path,
    world: &dyn UpdateWorld,
) -> Result<(), UpdateError> {
    if job
        .program
        .parent()
        .is_some_and(|app| world.for_all_users(app))
    {
        // Its version under Installed apps, shortcuts and uninstaller are its setup's to renew.
        let detail = format!("{} takes its setup", job.program.display());
        return Err(error(UpdateProblem::Start, detail));
    }
    let (source, version) = accepted(job, download, Build::Portable)?;
    let staged = with_suffix(job.program, STAGED);
    let swapped = stage(source, &staged, world)
        .and_then(|()| prove_copy(job.keys, &version, download, &staged))
        .and_then(|()| swap(job.program, &staged, world));
    if swapped.is_err() {
        forget(world, &staged);
    }
    swapped
}

/// Whether `download` is a whole path to a file called what the app keeps a release's `build` as.
fn named_as_download(download: &Path, build: Build) -> bool {
    download.is_absolute() && download.file_name() == Some(build.kept().as_ref())
}

/// The open `download` and the version its folder names, when it is a plain file kept as the app keeps the `build` of
/// a version newer than the running one.
pub(super) fn accepted(
    job: &Replace<'_>,
    download: &Path,
    build: Build,
) -> Result<(File, String), UpdateError> {
    let refused = |why: &str| {
        let detail = format!("{}: {why}", download.display());
        error(UpdateProblem::Unsigned, detail)
    };
    let unread = |failure: io::Error| {
        let detail = format!("{}: {failure}", download.display());
        error(UpdateProblem::Damaged, detail)
    };
    if !named_as_download(download, build) {
        return Err(refused("it isn't named as a download"));
    }
    let folder = download
        .parent()
        .ok_or_else(|| refused("it is in no folder"))?;
    if is_link(&std::fs::symlink_metadata(folder).map_err(unread)?) {
        return Err(refused("its folder is a link"));
    }
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    match (version_or_none(&name), version_or_none(job.running)) {
        (Some(offered), Some(running)) if offered > running => {}
        _ => return Err(refused("it isn't newer than this version")),
    }
    let file = unfollowed(OpenOptions::new().read(true))
        .open(download)
        .map_err(unread)?;
    let metadata = file.metadata().map_err(unread)?;
    if is_link(&metadata) || !metadata.is_file() {
        return Err(refused("it isn't a plain file"));
    }
    Ok((file, name.into_owned()))
}

/// Copies what `source` holds to the new file `staged`, no more than a download may be.
pub(super) fn stage(
    source: File,
    staged: &Path,
    world: &dyn UpdateWorld,
) -> Result<(), UpdateError> {
    forget(world, staged);
    let copied = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(staged)
        .and_then(|mut file| {
            io::copy(&mut source.take(MAX_DOWNLOAD), &mut file)?;
            file.sync_all()
        });
    copied.map_err(|failure| {
        error(
            UpdateProblem::Copy,
            format!("writing {}: {failure}", staged.display()),
        )
    })
}

/// Moves `program` aside and `staged` into its place. The old one may still be running, so Windows deletes it at its
/// next restart; the app, without these rights, can't.
fn swap(program: &Path, staged: &Path, world: &dyn UpdateWorld) -> Result<(), UpdateError> {
    let previous = previous_of(program);
    if previous.exists() {
        world.remove(&previous).map_err(|failure| {
            error(
                UpdateProblem::Busy,
                format!("removing {}: {failure}", previous.display()),
            )
        })?;
    }
    move_aside(world, program, &previous)?;
    if let Err(failure) = world.rename(staged, program) {
        restore(world, program, &previous);
        return Err(error(
            UpdateProblem::Copy,
            format!("putting {} in place: {failure}", program.display()),
        ));
    }
    if let Err(failure) = world.delete_at_restart(&previous) {
        say(&format!(
            "{} stays until an administrator deletes it: {failure}",
            previous.display()
        ));
    }
    Ok(())
}
