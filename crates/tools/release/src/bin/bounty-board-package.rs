/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:23.217558
+ Revised: 	2026/12/21 14:32:23.217558
*/

//! `bounty-board-package`: see [`bounty_board_release::package`].

use bounty_board_release::{
    assets::Trusted,
    bridge::BridgeVerifier,
    package::{
        build::{Tools, build},
        cli::{World, run},
        fxc::system_fxc,
        inno::system_compiler,
        system::SystemRun,
    },
};
use bounty_board_update::signature::RELEASE_KEYS;
use std::process::ExitCode;

fn main() -> ExitCode {
    // The steps' progress, on standard error as the 0.x build logged it: the message alone.
    tracing_subscriber::fmt()
        .with_target(false)
        .without_time()
        .with_writer(std::io::stderr)
        .init();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let bridge = BridgeVerifier::pinned();
    let world = World {
        build: &build,
        run: &SystemRun,
        tools: Tools {
            iscc: &system_compiler,
            fxc: &system_fxc,
        },
        environ: &|name| std::env::var(name).ok(),
        trusted: Trusted {
            release: RELEASE_KEYS,
            bridge: &bridge,
        },
    };
    bounty_board_release::finish(run(&arguments, &world))
}
