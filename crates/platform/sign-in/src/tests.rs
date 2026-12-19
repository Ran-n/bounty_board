/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.676212
+ Revised: 	2026/12/16 03:56:14.565523
*/

//! The tests of the web windows. The real windows (WebView2, against the local fake site) are in `real_windows`;
//! every other test drives fakes (`fakes`): of the child process, of the page in a window, of the engine.

mod app_page;
mod app_window;
mod child_main;
mod fakes;
mod live;
mod os_refusals;
mod process;
mod reader_main;
mod real_engine;
mod real_windows;
mod unit;
mod unit_child;
mod unit_messages;
mod worker;
mod worker_visit;
