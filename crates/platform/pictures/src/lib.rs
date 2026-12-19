/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.080546
+ Revised: 	2026/12/15 18:57:22.986269
*/

//! Pictures on disk: prize, product and alert pictures downloaded, checked to be pictures, size-limited and kept.
//!
//! - [`names`]: the file a picture is kept in, named by its address's BLAKE3 hash and extension (the Python app's
//!   names, so its saved copies are found again).
//! - [`fetch`]: one picture downloaded within a deadline and a size cap, and checked to be a picture.
//! - [`files`]: [`HttpPictureFiles`], the [`PictureFiles`](bounty_board_core::pictures::PictureFiles) on disk.

pub mod fetch;
pub mod files;
pub mod names;
mod png_chunks;

pub use fetch::{Limits, fetch_picture};
pub use files::HttpPictureFiles;
pub use names::file_name;

#[cfg(test)]
mod tests;
