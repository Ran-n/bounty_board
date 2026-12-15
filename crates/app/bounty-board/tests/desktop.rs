/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.768988
+ Revised: 	2026/12/15 10:34:28.897377
*/

//! Desktop tests: the real executable on a scratch data folder, its window found by its process, captured with
//! `PrintWindow` and closed by each way out. The window is cloaked (`--test-driver`): it never shows, never takes
//! the keyboard; set `BOUNTY_BOARD_SHOW_TEST_WINDOW=1` to watch. Each run has its own data folder, so runs side
//! by side never meet.

#![cfg(windows)]

mod desktop {
    pub mod capture;
    pub mod driver;
    mod lifecycle;
    mod rendered;
}
