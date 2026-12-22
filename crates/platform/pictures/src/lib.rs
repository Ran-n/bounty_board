/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.080546
+ Revised: 	2026/12/22 15:42:23.686992
*/

//! Pictures on disk: prize, product and alert pictures downloaded, checked to be pictures, size-limited and kept.
//!
//! - [`names`]: the file a picture is kept in, named by its address's BLAKE3 hash and extension (the Python app's
//!   names, so its saved copies are found again).
//! - [`fetch`]: one picture downloaded within a deadline and a size cap, and checked to be a picture.
//! - [`reader`]: [`HttpPictureReader`], a picture read for the window while it has no saved copy.
//! - [`files`]: [`HttpPictureFiles`], the [`PictureFiles`](bounty_board_core::pictures::PictureFiles) on disk.

pub mod fetch;
pub mod files;
pub mod names;
mod png_chunks;
pub mod reader;

pub use fetch::{Limits, fetch_picture};
pub use files::HttpPictureFiles;
pub use files::PART_GRACE;
pub use names::{file_name, is_file_name, is_partial_name};
pub use reader::HttpPictureReader;

#[cfg(test)]
mod tests;
