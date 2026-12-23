/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:54.251335
+ Revised: 	2026/12/23 15:00:26.168554
*/

//! How a 0.x copy starts its update helper, and the environment a new version starts with.
//!
//! A 0.x copy runs the unpacked bridge zip's `pythonw.exe -m bounty_board --finish-update --source <new folder>
//! --target <app folder> --wait-pid <its pid> --from-version <its version>` ([`helper_argv`]) in that folder, with
//! [`helper_env`], detached ([`helper_launch`], all of it). [`FinishArgs::parse`] reads those arguments back for
//! the bridge zip's program.

use super::{DETACHED, FINISH_FLAG};
use crate::{
    packaged::{PYTHON_LAUNCHER, UPDATED_ENV, WAIT_PID_ENV},
    process::Launch,
};
use std::path::{Path, PathBuf};

/// Set by a built 0.x executable for its own Python; never passed on to another version.
pub const OWN_PYTHON: [&str; 3] = ["PYTHONHOME", "PYTHONPATH", "PYTHONINSPECT"];
/// The 0.x app's own code inside its built folder; its Python imported it straight from the zip.
pub const APP_CODE: [&str; 4] = ["data", "flutter_assets", "app", "app.zip"];
/// What separates the folders of `PYTHONPATH` (Python's `os.pathsep`).
pub const PATH_SEPARATOR: &str = if cfg!(windows) { ";" } else { ":" };

/// This process's environment without what belongs to a Python or to Flet (and without an earlier update's
/// flags), plus `extra`.
pub fn clean_env(extra: Vec<(String, String)>) -> Vec<(String, String)> {
    // Python's `os.environ` on Windows holds every name upper-cased (`str.upper`), so a name is matched that way.
    let added: Vec<String> = extra.iter().map(|(key, _)| key.to_uppercase()).collect();
    // A variable that isn't Unicode is left out: `std::env::vars` would panic on it, part-way through an update.
    let mut env: Vec<(String, String)> = std::env::vars_os()
        .filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)))
        .filter(|(key, _)| {
            let key = key.to_uppercase();
            !OWN_PYTHON.contains(&key.as_str())
                && !key.starts_with("FLET_")
                && key != UPDATED_ENV
                && key != WAIT_PID_ENV
                && !added.contains(&key)
        })
        .collect();
    env.extend(extra);
    env
}

/// The environment a 0.x copy gives the new version's Python: its own standard library, packages and code.
pub fn helper_env(prepared: &Path) -> Vec<(String, String)> {
    let code = APP_CODE
        .iter()
        .fold(prepared.to_path_buf(), |path, part| path.join(part));
    let shown = |path: &Path| path.display().to_string();
    // Joined as Python joins them: plain text, whatever the folder names hold.
    let path = [shown(&code), shown(&prepared.join("site-packages"))].join(PATH_SEPARATOR);
    clean_env(vec![
        ("PYTHONHOME".to_owned(), shown(prepared)),
        ("PYTHONPATH".to_owned(), path),
        ("PYTHONNOUSERSITE".to_owned(), "1".to_owned()),
        ("PYTHONDONTWRITEBYTECODE".to_owned(), "1".to_owned()),
    ])
}

/// The whole start of a 0.x copy's helper: [`helper_argv`] in the new version's folder, with [`helper_env`],
/// detached and windowless.
pub fn helper_launch(prepared: &Path, target: &Path, pid: u32, old_version: &str) -> Launch {
    let args = helper_args(prepared, target, pid, old_version);
    Launch {
        cwd: Some(prepared.to_path_buf()),
        env: Some(helper_env(prepared)),
        ..Launch::new(prepared.join(PYTHON_LAUNCHER), args, DETACHED)
    }
}

/// The command line a 0.x copy starts its helper with.
pub fn helper_argv(prepared: &Path, target: &Path, pid: u32, old_version: &str) -> Vec<String> {
    let program = prepared.join(PYTHON_LAUNCHER).display().to_string();
    std::iter::once(program)
        .chain(helper_args(prepared, target, pid, old_version))
        .collect()
}

/// [`helper_argv`] after the program.
fn helper_args(prepared: &Path, target: &Path, pid: u32, old_version: &str) -> Vec<String> {
    let shown = |path: &Path| path.display().to_string();
    vec![
        "-m".to_owned(),
        "bounty_board".to_owned(),
        FINISH_FLAG.to_owned(),
        "--source".to_owned(),
        shown(prepared),
        "--target".to_owned(),
        shown(target),
        "--wait-pid".to_owned(),
        pid.to_string(),
        "--from-version".to_owned(),
        old_version.to_owned(),
    ]
}

/// What a 0.x copy asked its helper to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinishArgs {
    pub source: PathBuf,
    pub target: PathBuf,
    pub wait_pid: u32,
    pub from_version: String,
}

impl FinishArgs {
    /// The helper's request in `args` (the arguments after the program: `-m bounty_board --finish-update …`), or
    /// `None` when they aren't one. As the 0.x parser had it, a missing pid is 0 and a missing version `unknown`.
    pub fn parse(args: &[&str]) -> Option<Self> {
        let [_, _, flag, rest @ ..] = args else {
            return None;
        };
        if args[..2] != ["-m", "bounty_board"] || *flag != FINISH_FLAG {
            return None;
        }
        let mut found = Self {
            source: PathBuf::new(),
            target: PathBuf::new(),
            wait_pid: 0,
            from_version: "unknown".to_owned(),
        };
        for pair in rest.chunks(2) {
            match pair {
                ["--source", value] => found.source = PathBuf::from(value),
                ["--target", value] => found.target = PathBuf::from(value),
                ["--wait-pid", value] => found.wait_pid = value.parse().ok()?,
                ["--from-version", value] => found.from_version = (*value).to_owned(),
                _ => return None,
            }
        }
        let given = !found.source.as_os_str().is_empty() && !found.target.as_os_str().is_empty();
        given.then_some(found)
    }
}
