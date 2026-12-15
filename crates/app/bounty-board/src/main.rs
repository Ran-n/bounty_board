/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.367490
+ Revised: 	2026/12/15 10:34:28.572229
*/

//! Bounty Board's entry point: restricts where libraries load from, answers `--help` and `--version`, opens the
//! log, and runs the app (`start`).

// A release build has no console window; a development build keeps one, so a run from a terminal shows the log
// and Ctrl+C reaches the app (`console`), as with the Python app run from source.
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

use bounty_board::{
    failure, logging,
    options::{Answer, Options},
    paths::DataFolder,
    run_header, start,
};
use std::{
    io::{self, Write},
    process::ExitCode,
    time::Instant,
};

fn main() -> ExitCode {
    let started = Instant::now();
    let search = restrict_library_search();
    let options = Options::parse(std::env::args_os().skip(1));
    // Answered before the log is opened: asking for the version leaves no trace.
    if let Some(answer) = options.as_ref().ok().and_then(answer) {
        return answered(&answer);
    }
    let data = match DataFolder::locate() {
        Ok(data) => data,
        Err(error) => {
            return failed(&format!(
                "Bounty Board couldn't create its data folder: {error}"
            ));
        }
    };
    let asked = match logging::init(&data.logs()) {
        Ok(asked) => asked,
        Err(error) => return failed(&format!("Bounty Board couldn't open its log: {error}")),
    };
    write_header(&data, &asked);
    if let Err(error) = search {
        tracing::warn!(target: "bounty_board::startup", %error, "library search not restricted");
    }
    let outcome = options
        .map_err(str::to_owned)
        .and_then(|options| start::run(&options, &data));
    let code = match outcome {
        Ok(()) => 0,
        Err(message) => {
            tracing::error!(target: "bounty_board::startup", "{message}");
            failure::report(&message);
            1
        }
    };
    let uptime = started.elapsed().as_secs();
    tracing::info!(target: "bounty_board::exit", code, uptime_s = uptime, "Bounty Board exited");
    ExitCode::from(code)
}

fn write_header(data: &DataFolder, asked: &logging::Asked) {
    for line in run_header::header_lines(data.root(), asked) {
        tracing::info!(target: "bounty_board::startup", "{line}");
    }
}

/// Let libraries load only from Windows' own folders and the app's, never from the working folder.
fn restrict_library_search() -> io::Result<()> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::LibraryLoader::{
            LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, SetDefaultDllDirectories,
        };
        // SAFETY: a flag value Windows documents for this call; nothing is loaded yet.
        if unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS) } == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

/// What `options` only ask the app to print, if they do.
fn answer(options: &Options) -> Option<String> {
    options.answer.map(|answer| match answer {
        Answer::Help => bounty_board::options::HELP.to_owned(),
        Answer::Version => format!("Bounty Board {}\n", env!("CARGO_PKG_VERSION")),
    })
}

fn answered(text: &str) -> ExitCode {
    match io::stdout().write_all(text.as_bytes()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => failed(&format!("Bounty Board couldn't write its output: {error}")),
    }
}

fn failed(message: &str) -> ExitCode {
    failure::report(message);
    ExitCode::FAILURE
}
