/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:23.814417
+ Revised: 	2026/12/21 17:41:58.983087
*/

//! `installer/bounty-board.iss` (`tests/test_installer.py`): its names are the app's own, it speaks every language
//! the app does, and, compiled for real under test-only names (so no real install is touched), it installs for the
//! current user with the uninstaller beside the app folder, refuses while the app runs, survives an update from
//! inside the app (this app's, and a 0.x copy's through the bridge), upgrades a 0.19 install in place, and uninstalls
//! everything it and the app put there except the user's data. Skipped, saying so, where Inno Setup isn't installed.

#![cfg(windows)]

#[path = "installer/app_id.rs"]
mod app_id;
#[path = "installer/compile.rs"]
mod compile;
#[path = "installer/installs.rs"]
mod installs;
#[path = "installer/person.rs"]
mod person;
#[path = "installer/release.rs"]
mod release;
#[path = "installer/script.rs"]
mod script;
#[path = "installer/support.rs"]
mod support;
#[path = "installer/updates.rs"]
mod updates;
#[path = "installer/upgrade.rs"]
mod upgrade;
