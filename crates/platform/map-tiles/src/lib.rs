/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:51.863312
+ Revised: 	2026/12/15 19:35:40.542098
*/

//! The map's tiles (Esri's light and dark gray canvas, base and place names): [`EsriTiles`], the
//! [`TileSource`](bounty_board_map::TileSource) the map draws from, fetched over the app's HTTP client, kept in a
//! disk cache and decoded to RGBA pixels.
//!
//! - **Addresses** are the Python app's (`ui/views/map.py`, `TILES`): `<base>/<service>/MapServer/tile/z/y/x`.
//! - **Cache.** Each tile is kept as the bytes the server sent, at `<cache>/<service>/<z>/<x>/<y>.tile`, written
//!   atomically and only once it has decoded (an error page is never kept). A kept tile younger than the cache's
//!   age limit ([`MAX_AGE`] by default) is used without asking the server; an older one is fetched again, and
//!   still used while the server can't be reached (offline, the map keeps the places it has seen). A kept file
//!   that no longer decodes is deleted with a warning and fetched again.
//! - **Failures** come back as [`TileError`](bounty_board_map::TileError) and are logged at debug level only:
//!   every tile of an offline map fails, and the map says so once
//!   ([`TileOutage`](bounty_board_map::TileOutage)).
//!
//! Log lines go to the `bounty_board::map_tiles` target.

mod cache;
mod esri;

pub use esri::{ESRI_BASE, EsriTiles, MAX_AGE, TILE_LIMIT, service};

/// The log target of this crate.
const TARGET: &str = "bounty_board::map_tiles";

#[cfg(test)]
mod tests;
