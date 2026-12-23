/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 07:37:12.992507
+ Revised: 	2026/12/23 07:47:16.411450
*/

//! With [`super::Twist::RealTiles`], the map draws Esri's real tiles instead of the made-up ones, only for the README's
//! Map picture. They come only through the proxy a variable names (Tor's, for example), never straight from this PC,
//! and nothing else of the demo reaches out. The made-up tiles are in `pictures.rs`; the real source in
//! `bounty_board_map_tiles`.

use crate::paths::DataFolder;
use bounty_board_http::{Client, PROXY_VARIABLES, Route};
use bounty_board_map_tiles::EsriTiles;

/// Where the real tiles are kept, in the demo's data folder (as a person's run keeps them).
const TILES_FOLDER: &str = "map_tiles";

/// Why the real tiles can't be had.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RealTilesError {
    #[error(
        "the real map tiles go only through a proxy: set ALL_PROXY (for Tor, socks5h://127.0.0.1:9050)"
    )]
    NoProxy,
    #[error("the proxy for the real map tiles can't be used: {0}")]
    Proxy(String),
}

/// The proxy the first set of [`PROXY_VARIABLES`] names, as `variable` reads them.
pub fn proxy(variable: impl Fn(&str) -> Option<String>) -> Result<String, RealTilesError> {
    PROXY_VARIABLES
        .iter()
        .filter_map(|name| variable(name))
        .map(|value| value.trim().to_owned())
        .find(|value| !value.is_empty())
        .ok_or(RealTilesError::NoProxy)
}

/// Esri's tiles kept in `folder`, through the proxy `variable` names; refused without one.
pub fn real_tiles(
    folder: &DataFolder,
    variable: impl Fn(&str) -> Option<String>,
) -> Result<EsriTiles, RealTilesError> {
    let address = proxy(variable)?;
    let client = Client::new(&Route::Proxy(address))
        .map_err(|error| RealTilesError::Proxy(error.to_string()))?;
    tracing::info!(target: "bounty_board::demo", "the map draws the real tiles, through the proxy");
    Ok(EsriTiles::new(folder.root().join(TILES_FOLDER), client))
}
