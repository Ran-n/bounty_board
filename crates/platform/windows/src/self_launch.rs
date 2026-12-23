/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:52.642254
+ Revised: 	2026/12/15 20:49:52.642254
*/

//! The command that starts this app again (`adapters/windows/self_launch.py`): its own program with the given
//! options. The Python app needed its interpreter for that (`pythonw -m bounty_board`, the shipped `pythonw.exe`
//! in the Flet build); here the program is the app, built from source or released alike.

use crate::packaged::Packaged;
use std::{ffi::OsString, path::PathBuf};

/// Starts this app with `args`: the release build's program, else the one running.
pub fn app_argv(packaged: &Packaged, args: &[&str]) -> Vec<OsString> {
    let program = packaged
        .host_executable()
        .or_else(|| packaged.program().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from(crate::packaged::EXECUTABLE));
    std::iter::once(program.into_os_string())
        .chain(args.iter().map(OsString::from))
        .collect()
}
