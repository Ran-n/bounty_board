/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.095846
+ Revised: 	2026/12/20 23:23:57.205335
*/

//! The tests' half of the UI tests: start the real window in a process of its own, cloaked; post it the messages
//! Windows would send for a click, typing or a wheel turn; ask it what it shows; capture it; compare with a reviewed
//! baseline. It never moves the real mouse, presses a real key or takes the focus, so whoever is at the machine
//! keeps working, and it only touches windows of the processes it started, found by process ID.
//!
//! Posted input arrives a little later, and a request to the driver can overtake it: after posting, wait for what
//! it should do ([`App::wait_for`]), never for a time.

pub mod baseline;
pub mod capture;
mod find;
mod input;
mod launch;
mod process;
mod protocol;
mod scratch;
mod show;
mod state;

pub use input::{Key, Notches};
pub use launch::Launch;
pub use process::{App, Appearance, ERRORS_LOG, MAIN_LOG};
pub use scratch::scratch;
pub use show::Show;
pub use state::{Place, State};
/// A window, as Windows names it.
pub use windows_sys::Win32::Foundation::HWND;
