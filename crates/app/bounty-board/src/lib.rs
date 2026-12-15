/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.060783
+ Revised: 	2026/12/15 10:34:28.294710
*/

//! Bounty Board's composition root: the command line, the data folder, the logs, the one running copy, the
//! installer's mark and the shutdown every quit path ends in. The window is `bounty-board-ui-workspace`'s.

pub mod console;
pub mod failure;
pub mod instance;
pub mod logging;
pub mod options;
pub mod paths;
pub mod run_header;
pub mod running_mark;
pub mod shutdown;
pub mod start;
