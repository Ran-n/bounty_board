/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.425665
+ Revised: 	2026/12/16 04:26:14.543174
*/

//! Fakes of a window's child process, of the page in a window and of the browser engine: nothing here opens a
//! window or starts a process.

mod faulty;
mod page;
mod process;

pub(crate) use faulty::{Faulty, FaultySpawner, Step, spawner};
pub(crate) use page::{FakeEngine, FakeView, Lines, THREW};
pub(crate) use process::{FakeSpawner, Started};
