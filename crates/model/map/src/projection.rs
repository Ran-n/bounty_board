/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:30.502259
+ Revised: 	2026/12/22 15:35:58.242956
*/

//! Web Mercator pixels: where a point is at a zoom, the point at a pixel, and the pixels a view shows.

use bounty_board_core::geo::Coordinates;

/// Web Mercator pixels across the world at zoom 0.
pub const TILE_SIZE: f64 = 256.0;

/// The latitude the projection stops at (the edge of the square world tile); the camera's centre stops there too.
pub(crate) const LATITUDE_LIMIT: f64 = 85.0511;

/// A rectangle in Web Mercator pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PixelBox {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl PixelBox {
    /// The `size`-wide square centred on (`x`, `y`).
    pub(crate) fn square(x: f64, y: f64, size: f64) -> Self {
        Self {
            left: x - size / 2.0,
            top: y - size / 2.0,
            right: x + size / 2.0,
            bottom: y + size / 2.0,
        }
    }

    /// Whether the two share any area (touching edges don't count).
    pub(crate) fn overlaps(&self, other: &Self) -> bool {
        self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }

    /// Whether `self` lies wholly inside `outer` (edges may touch).
    pub(crate) fn inside(&self, outer: &Self) -> bool {
        outer.left <= self.left
            && self.right <= outer.right
            && outer.top <= self.top
            && self.bottom <= outer.bottom
    }
}

/// A width and a height, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

fn scale(zoom: f64) -> f64 {
    TILE_SIZE * 2f64.powf(zoom)
}

/// Web Mercator pixel (x, y) of a point at `zoom`; latitudes past ±85.0511° are held at it.
pub fn project(latitude: f64, longitude: f64, zoom: f64) -> (f64, f64) {
    let scale = scale(zoom);
    let sin = latitude
        .clamp(-LATITUDE_LIMIT, LATITUDE_LIMIT)
        .to_radians()
        .sin();
    let x = (longitude + 180.0) / 360.0 * scale;
    let y = (0.5 - ((1.0 + sin) / (1.0 - sin)).ln() / (4.0 * std::f64::consts::PI)) * scale;
    (x, y)
}

/// (latitude, longitude) of a Web Mercator pixel at `zoom`.
pub fn unproject(x: f64, y: f64, zoom: f64) -> (f64, f64) {
    let scale = scale(zoom);
    let latitude = (std::f64::consts::PI * (1.0 - 2.0 * y / scale))
        .sinh()
        .atan()
        .to_degrees();
    (latitude, x / scale * 360.0 - 180.0)
}

/// The pixels at `zoom` a map of `size` centred on `centre` shows.
pub fn view_box(centre: Coordinates, zoom: f64, size: Size) -> PixelBox {
    let (x, y) = project(centre.latitude, centre.longitude, zoom);
    PixelBox {
        left: x - size.width / 2.0,
        top: y - size.height / 2.0,
        right: x + size.width / 2.0,
        bottom: y + size.height / 2.0,
    }
}
