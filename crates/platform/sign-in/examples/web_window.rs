/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.899706
+ Revised: 	2026/12/16 03:56:13.698524
*/

//! The window's process for the tests of `bounty-board-sign-in`: what `bounty-board.exe sign-in` and `… read-page`
//! run in the app, its log lines on its standard error.
//!
//! The code is returned from `main`, not given to `std::process::exit`: that ends the process at once on Windows,
//! and a coverage run would lose what the window ran.

use std::process::ExitCode;

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();
    let mode = std::env::args().nth(1).unwrap_or_default();
    let code = bounty_board_sign_in::child::main(&mode);
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
