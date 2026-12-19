/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:52.434194
+ Revised: 	2026/12/16 01:03:14.017098
*/

//! Starting another program, detached from this one, behind a trait so tests see what would start.

#[cfg(windows)]
mod win;

#[cfg(windows)]
pub use win::environment_block;

use std::{ffi::OsString, io, path::PathBuf};

/// No console window for the started program.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Not attached to this program's console.
pub const DETACHED_PROCESS: u32 = 0x0000_0008;
/// Its own group, so Ctrl+C in this program's console doesn't reach it.
pub const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// One program to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub program: PathBuf,
    /// Its arguments, each its own (never one shell string).
    pub args: Vec<OsString>,
    /// Its working folder; this program's when `None`.
    pub cwd: Option<PathBuf>,
    /// Its whole environment; this program's when `None`.
    pub env: Option<Vec<(String, String)>>,
    /// Windows' process creation flags.
    pub flags: u32,
}

impl Launch {
    /// `program` with `args`, in this program's folder and environment.
    pub fn new(
        program: impl Into<PathBuf>,
        args: impl IntoIterator<Item = impl Into<OsString>>,
        flags: u32,
    ) -> Self {
        Self {
            program: program.into(),
            args: args.into_iter().map(Into::into).collect(),
            cwd: None,
            env: None,
            flags,
        }
    }

    /// The argument list as text, the program first.
    pub fn argv(&self) -> Vec<String> {
        std::iter::once(self.program.as_os_str())
            .chain(self.args.iter().map(OsString::as_os_str))
            .map(|part| part.to_string_lossy().into_owned())
            .collect()
    }

    /// The value of `name` in its environment, when it is given one.
    pub fn env_value(&self, name: &str) -> Option<&str> {
        self.env
            .as_ref()?
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// Starts programs.
pub trait Spawner: Send + Sync {
    /// Starts `launch` and lets it run on its own; Windows' refusal as the error.
    fn spawn(&self, launch: &Launch) -> io::Result<()>;
}

/// The real [`Spawner`], as the Python app's `Popen(..., close_fds=True)`: the program gets no handle of this one
/// (Windows is told to pass none on), no standard streams, and the flags as given. The command line is built as
/// Python builds it ([`command_line`]), and the program is found as Windows finds the first word of it.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemSpawner;

impl Spawner for SystemSpawner {
    #[cfg(windows)]
    fn spawn(&self, launch: &Launch) -> io::Result<()> {
        win::spawn(launch)
    }

    #[cfg(not(windows))]
    fn spawn(&self, launch: &Launch) -> io::Result<()> {
        let mut command = std::process::Command::new(&launch.program);
        command
            .args(&launch.args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        if let Some(cwd) = &launch.cwd {
            command.current_dir(cwd);
        }
        if let Some(env) = &launch.env {
            command
                .env_clear()
                .envs(env.iter().map(|(key, value)| (key, value)));
        }
        // The child runs on its own: it is never waited for, so dropping its handle is all there is to do.
        command.spawn().map(drop)
    }
}

/// The command line of `argv` (UTF-16 code units, no terminating zero) as Python's `subprocess.list2cmdline`
/// writes it: an argument with a space or a tab, or an empty one, in double quotes; a double quote escaped with a
/// backslash, and the backslashes before it doubled; other backslashes as they are.
pub fn command_line(argv: &[Vec<u16>]) -> Vec<u16> {
    const SPACE: u16 = b' ' as u16;
    const TAB: u16 = b'\t' as u16;
    const QUOTE: u16 = b'"' as u16;
    const BACKSLASH: u16 = b'\\' as u16;
    let mut line = Vec::new();
    for (index, arg) in argv.iter().enumerate() {
        if index > 0 {
            line.push(SPACE);
        }
        let quoted = arg.is_empty() || arg.contains(&SPACE) || arg.contains(&TAB);
        if quoted {
            line.push(QUOTE);
        }
        let mut backslashes = 0;
        for &unit in arg {
            match unit {
                BACKSLASH => backslashes += 1,
                QUOTE => {
                    line.extend(std::iter::repeat_n(BACKSLASH, backslashes * 2 + 1));
                    line.push(QUOTE);
                    backslashes = 0;
                }
                _ => {
                    line.extend(std::iter::repeat_n(BACKSLASH, backslashes));
                    line.push(unit);
                    backslashes = 0;
                }
            }
        }
        // Backslashes at the end stay; before the closing quote they are doubled, so it still closes.
        let trailing = if quoted { backslashes * 2 } else { backslashes };
        line.extend(std::iter::repeat_n(BACKSLASH, trailing));
        if quoted {
            line.push(QUOTE);
        }
    }
    line
}
