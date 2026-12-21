/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:22.366949
+ Revised: 	2026/12/21 14:32:22.366949
*/

//! `bounty-board-package`: the Windows release build, the Rust app's successor of the 0.x `scripts/build_windows.py`.
//!
//! - `build` compiles the release (`cargo build --release` with [`RELEASE_TARGET_ENV`] set, the app and the bridge's
//!   `pythonw.exe`), checks the program answers `--version` with this checkout's version, and writes to `dist`: the
//!   portable executable, the per-user installer (Inno Setup, `installer/bounty-board.iss`) and the bridge zip 0.x
//!   copies update from, each with its `.b3`. All three names come from [`bounty_board_update::names`], the one
//!   definition `bounty-board-asset-name` prints too. `--no-build` packs the release build already there.
//! - `sign` is the maintainer's step, never CI's: it signs the three files with the release keys read from
//!   [`MINISIGN_KEY_ENV`] and [`BRIDGE_KEY_ENV`], then checks every signature against the keys built into the app.
//!   Without both keys, or with one the app doesn't trust, it signs nothing and says why.
//! - `check` holds a folder to what a release carries: every file there, each `.b3` true, and with `--signed` every
//!   signature checked; `--exact` also refuses any other file.
//! - `notes <tag>` checks the tag names this checkout's version and prints that version's CHANGELOG section, the
//!   release notes.
//!
//! No step gets a key in its environment ([`system::child_env`]), and no message ever shows one.

pub mod build;
pub mod checks;
pub mod cli;
pub mod fxc;
pub mod inno;
pub mod signing;
pub mod system;

pub use bounty_board_update::names::RELEASE_TARGET_ENV;

/// The release key that signs the portable executable and the installer (`.minisig`): 64 hex digits, what
/// `bounty-board-sign keygen` wrote.
pub const MINISIGN_KEY_ENV: &str = "BOUNTY_BOARD_MINISIGN_KEY";
/// The 0.x release key, which signs the bridge zip's `.sig` (URL-safe base64 without padding): the variable the 0.x
/// build read it from.
pub const BRIDGE_KEY_ENV: &str = "BOUNTY_BOARD_SIGNING_KEY";
/// Every variable a key is read from: no build step is given them.
pub const KEY_ENVS: [&str; 2] = [MINISIGN_KEY_ENV, BRIDGE_KEY_ENV];
/// Shipped in the bridge zip beside the app; the installer shows it on its own page.
pub const LICENCE_FILE: &str = "LICENSE";
/// The app's icon (every frame of the 0.x app's drawn icon), which the installer shows too.
pub const ICON: [&str; 3] = ["assets", "icons", "bounty-board.ico"];
/// The installer's script, from the checkout's root.
pub const INSTALLER_SCRIPT: [&str; 2] = ["installer", "bounty-board.iss"];
/// The bridge zip's stand-in for the 0.x copies' `pythonw.exe`: the program they start to finish an update.
pub const HELPER: &str = "pythonw.exe";
/// The packages and programs a release builds.
pub const CARGO_BUILD: [&str; 9] = [
    "build",
    "--locked",
    "--release",
    "-p",
    "bounty-board",
    "--bin",
    "bounty-board",
    "--bin",
    "pythonw",
];

const TARGET: &str = "bounty_board::package";
