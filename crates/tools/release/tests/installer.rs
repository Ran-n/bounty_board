/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:23.814417
+ Revised: 	2026/12/24 19:21:28.396473
*/

//! `installer/bounty-board.iss` (`tests/test_installer.py`): its names are the app's own, it speaks every language
//! the app does, and, compiled for real under test-only names (so no real install is touched), it installs for the
//! current user (and, as an administrator, for all users) with the uninstaller beside the app folder, refuses while the app runs, survives an update from
//! inside the app (this app's, and a 0.x copy's through the bridge), upgrades a 0.19 install in place, and uninstalls
//! everything it and the app put there except the user's data. Skipped, saying so, where Inno Setup isn't installed.
//! A real 0.19 copy, installed by its own installer, is upgraded by this one and updates itself to this app through
//! the bridge, this app then taking its data over (`zero_nineteen.rs`, `bridge.rs`; opt-in).

#![cfg(windows)]

#[path = "installer/all_users.rs"]
mod all_users;
#[path = "installer/app_id.rs"]
mod app_id;
#[path = "installer/bridge.rs"]
mod bridge;
/// The data folder the last 0.x left, and what this app must make of it (the app's own hand-over tests share it).
#[path = "../../../app/bounty-board/tests/handover/check.rs"]
mod check;
#[path = "installer/compile.rs"]
mod compile;
#[path = "installer/folders.rs"]
mod folders;
#[path = "installer/installs.rs"]
mod installs;
#[path = "../../../app/bounty-board/tests/handover/logged.rs"]
mod logged;
#[path = "installer/person.rs"]
mod person;
#[path = "installer/processes.rs"]
mod processes;
#[path = "installer/release.rs"]
mod release;
#[path = "installer/script.rs"]
mod script;
#[path = "installer/setup_updates.rs"]
mod setup_updates;
#[path = "installer/setup_world.rs"]
mod setup_world;
#[path = "installer/support.rs"]
mod support;
#[path = "installer/updates.rs"]
mod updates;
#[path = "installer/upgrade.rs"]
mod upgrade;
#[path = "installer/zero_nineteen.rs"]
mod zero_nineteen;
