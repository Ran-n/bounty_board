/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:33.531027
+ Revised: 	2026/12/21 14:48:06.729783
*/

//! The start-at-logon entry a 0.x copy left (`pythonw.exe -c …` starting `bounty-board.exe` with
//! `BOUNTY_BOARD_MINIMIZED=1`) would, after the update, start a program that no longer exists: once at each start it is
//! rewritten to start this one (`RegistryAutostart::carry_over`), before the setting is brought in line with the entry.

use bounty_board_windows::RegistryAutostart;
use std::path::Path;

const TARGET: &str = "bounty_board::main";

/// Carry a 0.x logon entry of the copy in `folder` over to `autostart`'s command. A registry that refuses (a policy
/// on the Run key) is logged, and the app still starts.
pub fn carry_over_logon(autostart: &RegistryAutostart, folder: &Path) {
    if let Err(error) = autostart.carry_over(folder) {
        tracing::error!(target: TARGET, "the start-at-logon entry could not be brought in line with the setting: {error}");
    }
}
