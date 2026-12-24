/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:53.957987
+ Revised: 	2026/12/24 19:21:26.431252
*/

//! The tests of the Windows side, on fakes, scratch folders and a scratch registry key.

mod autostart;
mod browsers;
mod fakes;
mod folders;
mod icon;
mod installed;
mod open_commands;
mod packaged;
mod process;
mod progress;
mod properties;
#[cfg(windows)]
mod scratch_pc;
mod system_locale;
mod tray;
mod update_all_users;
mod update_elevated;
mod update_finish;
mod update_helper;
mod update_install;
mod update_setup;
mod update_wait;
mod update_world;
