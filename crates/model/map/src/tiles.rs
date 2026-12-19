/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:30.826736
+ Revised: 	2026/12/15 19:35:30.826736
*/

//! The basemap's tiles: the [`TileSource`] port they come through (Esri's light or dark gray canvas, following the
//! theme, with its place names on a layer of their own), the credits the map shows, and [`TileOutage`], which
//! says once that tiles fail to load (every tile of an offline map fails), not once per tile.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::TARGET;

/// The closest zoom the tiles are drawn at; the map zooms past it by enlarging them.
pub const TILE_MAX_ZOOM: u8 = 16;
/// The tiles' credits, as their licence asks.
pub const ESRI_ATTRIBUTION: &str = "Esri, HERE, Garmin and the GIS user community";
/// Where the credits link to.
pub const ESRI_TERMS: &str = "https://www.esri.com/en-us/legal/terms/full-master-agreement";
/// Where the OpenStreetMap credit links to.
pub const OSM_COPYRIGHT: &str = "https://www.openstreetmap.org/copyright";
/// The i18n key of the note shown while tiles fail to load.
pub const TILES_UNAVAILABLE: &str = "map.tiles_unavailable";

/// Whether the theme is light or dark: the basemap follows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shade {
    Light,
    Dark,
}

/// One of the basemap's layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TileLayer {
    /// Land, water and roads.
    Base(Shade),
    /// Place names, drawn over the base.
    Reference(Shade),
}

impl TileLayer {
    /// The layers of the basemap for a theme of `shade`, bottom first.
    pub fn for_shade(shade: Shade) -> [Self; 2] {
        [Self::Base(shade), Self::Reference(shade)]
    }
}

/// One tile: its layer, zoom and column (`x`) and row (`y`) in that zoom's grid of 2^zoom × 2^zoom tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TileKey {
    pub layer: TileLayer,
    pub zoom: u8,
    pub x: u32,
    pub y: u32,
}

impl TileKey {
    pub fn new(layer: TileLayer, zoom: u8, x: u32, y: u32) -> Self {
        Self { layer, zoom, x, y }
    }

    /// Whether the tile exists: its zoom at most [`TILE_MAX_ZOOM`], its column and row inside the grid.
    pub fn in_range(&self) -> bool {
        self.zoom <= TILE_MAX_ZOOM && self.x >> self.zoom == 0 && self.y >> self.zoom == 0
    }
}

impl fmt::Display for TileKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}/{}", self.zoom, self.x, self.y)
    }
}

/// A decoded tile: `width` × `height` pixels, four bytes each (red, green, blue, alpha), row by row.
#[derive(Clone, PartialEq, Eq)]
pub struct Tile {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl fmt::Debug for Tile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Tile({}×{})", self.width, self.height)
    }
}

/// Why a tile could not be given.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TileError {
    /// No such tile: past the closest zoom, or outside the grid. Nothing was asked of the server.
    #[error("tile {0} is outside the map")]
    OutOfRange(TileKey),
    /// The tile could not be fetched and no copy of it is kept (offline, or the server refused).
    #[error("tile unavailable: {0}")]
    Unavailable(String),
    /// What came back is not a picture.
    #[error("tile unreadable: {0}")]
    Undecodable(String),
}

/// Where the map's tiles come from. Called off the window's thread: it may wait on the network.
pub trait TileSource: Send + Sync {
    /// The tile at `key`, from the kept copy or the server.
    fn tile(&self, key: TileKey) -> Result<Tile, TileError>;
}

/// Whether the basemap's tiles are failing to load, said once per map: the first failure logs one warning and
/// shows a note ([`TileOutage::note`]); the rest are quiet. A rebuilt map starts over ([`TileOutage::reset`]).
#[derive(Debug, Default)]
pub struct TileOutage {
    down: AtomicBool,
}

impl TileOutage {
    /// A tile failed to load: `true` the first time (log the warning, show the note), `false` afterwards.
    pub fn failed(&self) -> bool {
        let first = !self.down.swap(true, Ordering::AcqRel);
        if first {
            tracing::warn!(target: TARGET, "map tiles failed to load; the basemap stays blank (offline?)");
        }
        first
    }

    /// Whether a tile has failed since the map was built.
    pub fn is_down(&self) -> bool {
        self.down.load(Ordering::Acquire)
    }

    /// The map was built again: its tiles are tried afresh.
    pub fn reset(&self) {
        self.down.store(false, Ordering::Release);
    }

    /// The note shown while tiles fail, in the chosen language.
    pub fn note() -> String {
        bounty_board_i18n::t(TILES_UNAVAILABLE)
    }
}
