/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:34.060041
+ Revised: 	2026/12/22 15:40:15.344168
*/

//! [`EsriTiles`]: the basemap's tiles from Esri's canvas services, through the disk cache.

use std::path::PathBuf;
use std::time::Duration;

use bounty_board_http::{Client, Request, Response};
use bounty_board_map::{Shade, Tile, TileError, TileKey, TileLayer, TileSource};

use crate::TARGET;
use crate::cache::{Kept, TileCache, decode};

/// Where Esri's canvas services are.
pub const ESRI_BASE: &str = "https://server.arcgisonline.com/ArcGIS/rest/services/Canvas";
/// How long a kept tile is used without asking the server again.
pub const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// The largest tile accepted, in bytes (Esri's are a few tens of kilobytes).
pub const TILE_LIMIT: u64 = 1024 * 1024;

/// The Esri service that draws `layer`.
pub fn service(layer: TileLayer) -> &'static str {
    match layer {
        TileLayer::Base(Shade::Light) => "World_Light_Gray_Base",
        TileLayer::Reference(Shade::Light) => "World_Light_Gray_Reference",
        TileLayer::Base(Shade::Dark) => "World_Dark_Gray_Base",
        TileLayer::Reference(Shade::Dark) => "World_Dark_Gray_Reference",
    }
}

/// The basemap's tiles: from the disk cache when a fresh copy is kept, else from Esri.
#[derive(Clone)]
pub struct EsriTiles {
    client: Client,
    cache: TileCache,
    base: String,
}

impl EsriTiles {
    /// Tiles from Esri, kept in `cache_dir` for [`MAX_AGE`].
    pub fn new(cache_dir: impl Into<PathBuf>, client: Client) -> Self {
        Self {
            client,
            cache: TileCache::new(cache_dir.into(), MAX_AGE),
            base: ESRI_BASE.to_owned(),
        }
    }

    /// The same tiles from the services at `base` instead of Esri's (the tests' local server).
    pub fn with_base(self, base: impl Into<String>) -> Self {
        Self {
            base: base.into(),
            ..self
        }
    }

    /// The same tiles, a kept copy used for `max_age` before it is fetched again.
    pub fn with_max_age(mut self, max_age: Duration) -> Self {
        self.cache.max_age = max_age;
        self
    }

    /// The same tiles, the kept ones held to `bytes` on disk rather than [`CACHE_LIMIT`](crate::CACHE_LIMIT).
    pub fn with_cache_limit(mut self, bytes: u64) -> Self {
        self.cache.bounds.limit = bytes;
        self
    }

    /// The tile's address: `<base>/<service>/MapServer/tile/<z>/<y>/<x>`.
    pub fn url(&self, key: TileKey) -> String {
        format!(
            "{}/{}/MapServer/tile/{}/{}/{}",
            self.base,
            service(key.layer),
            key.zoom,
            key.y,
            key.x
        )
    }

    /// Where the tile is kept (whether it is there or not).
    pub fn path_for(&self, key: TileKey) -> PathBuf {
        self.cache.path_for(key)
    }

    /// The tile from the server, kept once it has decoded. A tile that can't be kept is still given (logged).
    fn fetch(&self, key: TileKey) -> Result<Tile, TileError> {
        let request = Request::get(self.url(key)).limit(TILE_LIMIT);
        let answer = self
            .client
            .send(&request)
            .and_then(Response::error_for_status)
            .map_err(|error| TileError::Unavailable(error.to_string()))?;
        let tile = decode(answer.bytes())
            .map_err(|error| TileError::Undecodable(format!("{}: {error}", answer.url())))?;
        if let Err(error) = self.cache.save(key, answer.bytes()) {
            let at = self.cache.path_for(key);
            tracing::error!(target: TARGET, "tile {key} can't be kept at {}: {error}", at.display());
        }
        Ok(tile)
    }
}

impl TileSource for EsriTiles {
    fn tile(&self, key: TileKey) -> Result<Tile, TileError> {
        if !key.in_range() {
            return Err(TileError::OutOfRange(key));
        }
        let stale = match self.cache.read(key) {
            Kept::Fresh(tile) => return Ok(tile),
            Kept::Stale(tile) => Some(tile),
            Kept::Missing => None,
        };
        match (self.fetch(key), stale) {
            (Err(error), Some(kept)) => {
                tracing::debug!(target: TARGET, "tile {key}: {error}; using the copy kept");
                Ok(kept)
            }
            (Err(error), None) => {
                tracing::debug!(target: TARGET, "tile {key}: {error}");
                Err(error)
            }
            (fetched, _) => fetched,
        }
    }
}
