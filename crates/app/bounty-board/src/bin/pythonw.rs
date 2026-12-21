/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:24.827956
+ Revised: 	2026/12/21 19:29:07.564691
*/

//! The bridge zip's `pythonw.exe`: see [`bounty_board::bridge_helper`]. It opens the app's log in the data folder and
//! sets the crash hooks first ([`bridge_helper::RealProcess`]); what the log can't hold is said in the start's error
//! box, in the system's language (it has no settings).

// Started detached by a 0.x copy: no console window, in any build for the user.
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

use bounty_board::{
    bridge_helper::{self, Helper, RealProcess},
    paths::DataFolder,
    start::pc,
};
use bounty_board_ui_workspace::Runner;
use bounty_board_windows::{process::SystemSpawner, registry::WinRegistry, update::SystemWorld};
use std::{process::ExitCode, sync::Arc};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut process = RealProcess::of_this_run();
    let data = match DataFolder::locate(Runner::Person) {
        Ok(data) => data,
        Err(error) => {
            pc::speak_the_systems(&pc::system_tag());
            return exit(bridge_helper::data_unusable(&error, &mut process));
        }
    };
    let world = SystemWorld::new(Arc::new(SystemSpawner), Arc::new(WinRegistry::new()));
    let helper = Helper {
        data: &data,
        world: &world,
        program: &std::env::current_exe(),
    };
    exit(helper.run(&args, &mut process))
}

fn exit(code: i32) -> ExitCode {
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
