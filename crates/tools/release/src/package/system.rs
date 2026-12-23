/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:23.109882
+ Revised: 	2026/12/21 14:32:23.109882
*/

//! The programs a build runs (cargo, the release program itself, Inno Setup's compiler), behind [`Run`] so the tests
//! can play each one, and the environment each gets: the build's own, without a key.

use super::KEY_ENVS;
use std::{
    ffi::OsString,
    io,
    path::PathBuf,
    process::{Command, Stdio},
};

/// One program to run, waited for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    /// The whole environment it gets.
    pub env: Vec<(OsString, OsString)>,
    pub output: Output,
}

/// What becomes of a step's standard output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// On the build's own, as the step writes it.
    Shown,
    /// Kept, for the build to read.
    Kept,
}

/// How a step ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    /// The exit code; `None` when it was ended another way.
    pub code: Option<i32>,
    /// Its standard output, when [`Output::Kept`].
    pub stdout: String,
}

impl Ran {
    pub fn succeeded(&self) -> bool {
        self.code == Some(0)
    }
}

/// Runs a [`Step`]; an error when the program couldn't be started at all.
pub trait Run {
    fn run(&self, step: &Step) -> io::Result<Ran>;
}

/// The real programs.
pub struct SystemRun;

impl Run for SystemRun {
    fn run(&self, step: &Step) -> io::Result<Ran> {
        let stdout = match step.output {
            Output::Shown => Stdio::inherit(),
            Output::Kept => Stdio::piped(),
        };
        let done = Command::new(&step.program)
            .args(&step.args)
            .current_dir(&step.cwd)
            .env_clear()
            .envs(step.env.iter().map(|(key, value)| (key, value)))
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(Stdio::inherit())
            .output()?;
        Ok(Ran {
            code: done.status.code(),
            stdout: String::from_utf8_lossy(&done.stdout).into_owned(),
        })
    }
}

/// The environment for a build step: `vars` (the build's own) without any key variable, whatever its case (Windows
/// names are case-blind), plus `extra`.
pub fn child_env(
    vars: impl IntoIterator<Item = (OsString, OsString)>,
    extra: &[(&str, &str)],
) -> Vec<(OsString, OsString)> {
    let named = |name: &OsString, wanted: &str| name.to_string_lossy().eq_ignore_ascii_case(wanted);
    let mut env: Vec<(OsString, OsString)> = vars
        .into_iter()
        .filter(|(name, _)| {
            !KEY_ENVS.iter().any(|key| named(name, key))
                && !extra.iter().any(|(key, _)| named(name, key))
        })
        .collect();
    env.extend(extra.iter().map(|(key, value)| (key.into(), value.into())));
    env
}

/// [`child_env`] of this process's environment.
pub fn own_child_env(extra: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
    child_env(std::env::vars_os(), extra)
}

/// Why `step` failed, in words: it couldn't start, or it ended with a code.
pub fn failed(step: &Step, ran: &io::Result<Ran>) -> Option<String> {
    let name = step
        .program
        .file_name()
        .unwrap_or(step.program.as_os_str())
        .to_string_lossy();
    match ran {
        Err(error) => Some(format!("{name} couldn't be started: {error}")),
        Ok(ran) if ran.succeeded() => None,
        Ok(Ran {
            code: Some(code), ..
        }) => Some(format!("{name} failed (exit code {code})")),
        Ok(Ran { code: None, .. }) => Some(format!("{name} was stopped before it finished")),
    }
}
