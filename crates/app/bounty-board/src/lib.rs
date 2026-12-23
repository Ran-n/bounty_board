/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.060783
+ Revised: 	2026/12/22 02:00:43.533914
*/

//! Bounty Board's composition root: the command line, the data folder, the logs, the one running copy, the
//! installer's mark and the shutdown every quit path ends in. The window is `bounty-board-ui-workspace`'s.

pub mod bridge_helper;
pub mod composition;
pub mod console;
pub mod crash_hooks;
#[cfg(feature = "test-driver")]
pub mod demo;
pub mod failure;
pub mod instance;
pub mod logging;
#[cfg(test)]
pub(crate) mod one_language;
pub mod options;
pub mod paths;
pub mod run_header;
pub mod shutdown;
pub mod start;
pub mod window;
