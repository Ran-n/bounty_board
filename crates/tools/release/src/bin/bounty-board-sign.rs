/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:55.097690
+ Revised: 	2026/12/15 20:49:55.097690
*/

//! `bounty-board-sign`: see [`bounty_board_release::sign`].

use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    bounty_board_release::finish(bounty_board_release::sign::run(&arguments))
}
