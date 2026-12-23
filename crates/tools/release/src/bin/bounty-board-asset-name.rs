/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:54.998493
+ Revised: 	2026/12/15 20:49:54.998493
*/

//! `bounty-board-asset-name`: see [`bounty_board_release::asset_name`].

use bounty_board_update::names::release_target;
use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let answer = bounty_board_release::asset_name::asked_name(&arguments, release_target());
    bounty_board_release::finish(answer)
}
