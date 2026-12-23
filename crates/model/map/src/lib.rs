/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:51.120314
+ Revised: 	2026/12/23 17:52:36.274517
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
//! What the Map tab shows is decided here too (the Python app's `ui/views/map.py` and `map_stores.py`, without the
//! drawing): the venues and their words ([`venues`], [`store_places`]), the pins of a zoom ([`pins`]), the tab's
//! choices ([`MapChoices`]) and what they leave on the map ([`Shown`]), the [`Camera`] and the tiles it shows
//! ([`tiles_in_view`]).
//!
//! Log lines go to the `bounty_board::map` target.

mod camera;
mod choices;
mod coverage;
pub mod dots;
mod grid;
mod labels;
pub mod pins;
mod places;
mod projection;
mod shown;
mod stacks;
mod steps;
pub mod store_places;
mod text;
mod tiles;
pub mod venues;
mod wide;

pub use camera::{
    Camera, EUROPE, FIT_MAX_ZOOM, FIT_PADDING, FOCUS_ZOOM, GUESS_VIEW, LONE_ZOOM, MAX_ZOOM,
    MIN_ZOOM, ZOOM_STEP,
};
pub use choices::{Framing, MapChoices};
pub use coverage::{PlacedTile, tile_zoom, tiles_in_view};
pub use pins::{ClusterTap, Fill, Glyph, Pin, PinLayout, Tap, cluster_tap, lay_out};
pub use shown::{Read, Shown};
pub use store_places::{StorePlace, store_places};
pub use venues::{Entry, Ident, Marks, PinRole, entries};

pub use dots::{
    Anchor, LabelBackground, LabelBox, PinBox, Selection, dot_size, label_width, pin_box,
};
pub use labels::{Block, DotsMismatch, LabelLayout, Side, Spot, place_labels};
pub use places::{VenueWithoutCoordinates, located};
pub use projection::{PixelBox, Size, TILE_SIZE, project, unproject, view_box};
pub use stacks::{Fit, centre, centroid, fit_zoom, stack};
pub use steps::{Way, next_place};
pub use text::{EM_BOLD, EM_REGULAR, EM_WIDE, Weight, is_wide, text_width};
pub use tiles::{
    ESRI_ATTRIBUTION, ESRI_TERMS, OSM_COPYRIGHT, Shade, TILE_MAX_ZOOM, TILES_UNAVAILABLE, Tile,
    TileError, TileKey, TileLayer, TileOutage, TileSource,
};

/// The log target of this crate.
const TARGET: &str = "bounty_board::map";

#[cfg(test)]
mod tests;
