/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:51.120314
+ Revised: 	2026/12/16 00:57:01.953045
*/

//! The map's pure layout (the Python app's `ui/views/map_clusters.py` and the sizes of `ui/views/map_dots.py`):
//! the Web Mercator projection, dot and label sizes, stacking nearby venues into one dot, label placement without
//! overlaps, and fitting the view; and the [`TileSource`] port the map's tiles come through.
//!
//! Every venue is a dot centred on its point with a one-line label beside it ([`dots`]). [`stack`] groups venues
//! whose dots would sit on top of each other; the group's dot stands at the [`centroid`] of their real points, so
//! it is never somewhere none of them is. [`place_labels`] then puts, in priority order, each label right or else
//! left of its dot where it covers no dot and no label already placed; the rest are left off, so every venue
//! stays on the map as its dot.
//!
//! Log lines go to the `bounty_board::map` target.

pub mod dots;
mod grid;
mod labels;
mod places;
mod projection;
mod stacks;
mod text;
mod tiles;
mod wide;

pub use dots::{
    Anchor, LabelBackground, LabelBox, PinBox, Selection, dot_size, label_width, pin_box,
};
pub use labels::{Block, DotsMismatch, LabelLayout, Side, Spot, place_labels};
pub use places::{VenueWithoutCoordinates, located};
pub use projection::{PixelBox, Size, TILE_SIZE, project, unproject, view_box};
pub use stacks::{Fit, centre, centroid, fit_zoom, stack};
pub use text::{EM_BOLD, EM_REGULAR, EM_WIDE, Weight, is_wide, text_width};
pub use tiles::{
    ESRI_ATTRIBUTION, ESRI_TERMS, OSM_COPYRIGHT, Shade, TILE_MAX_ZOOM, TILES_UNAVAILABLE, Tile,
    TileError, TileKey, TileLayer, TileOutage, TileSource,
};

/// The log target of this crate.
const TARGET: &str = "bounty_board::map";

#[cfg(test)]
mod tests;
