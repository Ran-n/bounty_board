/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:44:01.532785
+ Revised: 	2026/12/21 01:44:01.532785
*/

//! Where the Map tab looks: a centre and a zoom, as the Python app's Flet map kept them. The tab moves its camera
//! itself (a drag, the wheel, the zoom buttons, a focus, "Show every pin"), so this is where a point on the screen
//! and a place on the earth meet.

use crate::projection::{Size, project, unproject};
use crate::stacks::{Fit, centre, fit_zoom};
use crate::{Spot, TILE_MAX_ZOOM};
use bounty_board_core::geo::Coordinates;
use bounty_board_settings::view_state::MapFilters;

/// The farthest the map zooms out.
pub const MIN_ZOOM: f64 = 2.0;
/// The closest it zooms in: two levels past the tiles' closest, which are enlarged there.
pub const MAX_ZOOM: f64 = TILE_MAX_ZOOM as f64 + 2.0;
/// The zoom a focused tournament or store is shown at.
pub const FOCUS_ZOOM: f64 = 11.0;
/// The zoom a map with fewer than two pins opens at.
pub const LONE_ZOOM: f64 = 4.5;
/// Room kept free around the pins when every pin is framed.
pub const FIT_PADDING: f64 = 64.0;
/// Framing every pin never zooms in closer than this.
pub const FIT_MAX_ZOOM: f64 = 9.0;
/// The map's size until the window has drawn it.
pub const GUESS_VIEW: Size = Size {
    width: 1000.0,
    height: 560.0,
};
/// Where a map with no pin looks: Europe.
pub const EUROPE: Coordinates = Coordinates {
    latitude: 48.5,
    longitude: 9.0,
};
/// How much a zoom button zooms.
pub const ZOOM_STEP: f64 = 1.0;
/// The farthest north or south the centre goes: the edge of the square world tile.
const LATITUDE_LIMIT: f64 = 85.0511;

/// A centre and a zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub centre: Coordinates,
    pub zoom: f64,
}

impl Camera {
    /// A camera on `centre` at `zoom`, held inside the map's zooms and the world's latitudes.
    pub fn new(centre: Coordinates, zoom: f64) -> Self {
        let latitude = centre.latitude.clamp(-LATITUDE_LIMIT, LATITUDE_LIMIT);
        let longitude = if (-180.0..=180.0).contains(&centre.longitude) {
            centre.longitude
        } else {
            (centre.longitude + 180.0).rem_euclid(360.0) - 180.0
        };
        Self {
            centre: Coordinates::new(latitude, longitude),
            zoom: zoom.clamp(MIN_ZOOM, MAX_ZOOM),
        }
    }

    /// Where the camera was left, when every one of its saved values is there (`None` until the map was moved).
    pub fn saved(filters: &MapFilters) -> Option<Self> {
        let (latitude, longitude, zoom) = (
            filters.center_latitude?,
            filters.center_longitude?,
            filters.zoom?,
        );
        Some(Self {
            centre: Coordinates::new(latitude, longitude),
            zoom,
        })
    }

    /// Writes the camera into the saved filters.
    pub fn save_into(&self, filters: &mut MapFilters) {
        filters.center_latitude = Some(self.centre.latitude);
        filters.center_longitude = Some(self.centre.longitude);
        filters.zoom = Some(self.zoom);
    }

    /// The camera that frames every one of `points` on a map of `size`; with fewer than two, the one there is (or
    /// Europe) at [`LONE_ZOOM`].
    pub fn framing(points: &[Coordinates], size: Size) -> Self {
        if points.len() < 2 {
            return Self::new(points.first().copied().unwrap_or(EUROPE), LONE_ZOOM);
        }
        let fit = Fit {
            size,
            padding: FIT_PADDING,
            max_zoom: FIT_MAX_ZOOM,
        };
        let zoom = fit_zoom(points, &fit).max(MIN_ZOOM);
        Self::new(middle_of(points), zoom)
    }

    /// The camera `by` zoom levels closer (farther when negative), on the same centre.
    #[must_use]
    pub fn zoomed(&self, by: f64) -> Self {
        Self::new(self.centre, self.zoom + by)
    }

    /// The camera `by` levels closer with the place under `at` (pixels from the map's top left corner) kept there,
    /// as the wheel zooms.
    #[must_use]
    pub fn zoomed_at(&self, by: f64, size: Size, at: (f64, f64)) -> Self {
        let place = self.place_at(size, at);
        let zoom = (self.zoom + by).clamp(MIN_ZOOM, MAX_ZOOM);
        let (x, y) = project(place.latitude, place.longitude, zoom);
        let (dx, dy) = (at.0 - size.width / 2.0, at.1 - size.height / 2.0);
        let (latitude, longitude) = unproject(x - dx, y - dy, zoom);
        Self::new(Coordinates::new(latitude, longitude), zoom)
    }

    /// The camera after the map was dragged by (`dx`, `dy`) pixels: what was under the pointer stays under it.
    #[must_use]
    pub fn panned(&self, dx: f64, dy: f64) -> Self {
        let (x, y) = project(self.centre.latitude, self.centre.longitude, self.zoom);
        let (latitude, longitude) = unproject(x - dx, y - dy, self.zoom);
        Self::new(Coordinates::new(latitude, longitude), self.zoom)
    }

    /// The place at `at`, in pixels from the top left corner of a map of `size`.
    pub fn place_at(&self, size: Size, at: (f64, f64)) -> Coordinates {
        let (x, y) = project(self.centre.latitude, self.centre.longitude, self.zoom);
        let (dx, dy) = (at.0 - size.width / 2.0, at.1 - size.height / 2.0);
        let (latitude, longitude) = unproject(x + dx, y + dy, self.zoom);
        Coordinates::new(latitude, longitude)
    }

    /// Where `place` is drawn, in pixels from the top left corner of a map of `size`.
    pub fn screen_of(&self, size: Size, place: Coordinates) -> (f64, f64) {
        let (cx, cy) = project(self.centre.latitude, self.centre.longitude, self.zoom);
        let (x, y) = project(place.latitude, place.longitude, self.zoom);
        (x - cx + size.width / 2.0, y - cy + size.height / 2.0)
    }
}

/// The middle of the box around `points` (in Web Mercator).
fn middle_of(points: &[Coordinates]) -> Coordinates {
    let spots: Vec<Spot> = points
        .iter()
        .map(|p| Spot::new(p.latitude, p.longitude, 0.0, 0.0))
        .collect();
    let (latitude, longitude) = centre(&spots).unwrap_or((EUROPE.latitude, EUROPE.longitude));
    Coordinates::new(latitude, longitude)
}
