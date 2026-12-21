/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.367490
+ Revised: 	2026/12/21 14:48:09.840252
*/

//! Bounty Board's entry point: takes what an update handed it out of the environment, restricts where libraries load
//! from, answers `--help` and `--version`, and runs what the command line asks for (`start::program`): the app or a
//! web window's process.

// A release build has no console window; a development build keeps one, so a run from a terminal shows the log
// and Ctrl+C reaches the app (`console`), as with the Python app run from source.
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

use bounty_board::{
    failure,
    options::{self, Answer, Entry, Options},
    start::{self, Handed, Real},
};
use bounty_board_ui_workspace::Runner;
use std::{
    io::{self, Write},
    process::ExitCode,
    time::Instant,
};

fn main() -> ExitCode {
    // First of all, while this is the only thread: no thread or child process may see an update's flags.
    let handed = Handed::take(Instant::now());
    let search = restrict_library_search();
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let runner = options::runner(&arguments);
    let entry = Entry::parse(arguments);
    let options = match &entry {
        Ok(Entry::App(options)) => *options,
        Ok(Entry::WebWindow(_)) => Options::default(),
        // As the Python app's command line, a person's wrong option is refused before anything is written; a test's
        // is logged in its own folder.
        Err(message) if runner == Runner::Person => return failed(message),
        Err(_) => Options {
            runner,
            ..Options::default()
        },
    };
    // Answered before the log is opened: asking for the version leaves no trace.
    if let Some(answer) = answer(&options) {
        return answered(&answer);
    }
    let options = Options {
        start: options.start.max(handed.start),
        ..options
    };
    let mut world = Real::new(options, &handed, search);
    let code = start::program(entry, &handed, &mut world);
    let uptime = handed.started.elapsed().as_secs();
    tracing::info!(target: "bounty_board::exit", code, uptime_s = uptime, "Bounty Board exited");
    ExitCode::from(code)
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
    failure::report(message, None);
    ExitCode::FAILURE
}
