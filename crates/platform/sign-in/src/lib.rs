/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.234096
+ Revised: 	2026/12/16 03:56:13.970256
*/

//! The web windows (`wry`/WebView2 in a child process of the app): the TCG+ sign-in and visit window, and the
//! hidden page reader for shops behind a bot wall.
//!
//! The app's side ([`AppSignInWindow`], [`PageWindow`]) starts the window's process ([`process`]) and reads its
//! answer; the window's own process runs [`child::main`] (`bounty-board.exe sign-in` or `… read-page`), which drives
//! the browser engine ([`engine`]) from the work in [`child`].

pub mod child;
#[cfg(windows)]
pub mod engine;
pub mod page;
pub mod process;
pub mod sign_in;

#[cfg(any(test, feature = "test-support"))]
pub mod test_site;

#[cfg(test)]
mod tests;

pub use page::{PageWindow, ReaderOptions};
pub use sign_in::{AppSignInWindow, Options};

const TARGET: &str = "bounty_board::sign_in";
