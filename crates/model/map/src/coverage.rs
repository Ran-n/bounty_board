/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:44:01.591840
+ Revised: 	2026/12/21 01:44:01.591840
*/

//! Which tiles a camera shows, and where each is drawn. Tiles come at whole zooms up to [`TILE_MAX_ZOOM`]; between
//! two, and past the closest, the nearest is drawn bigger or smaller, as Flet's map did. The world repeats east and
//! west, not north and south.

use crate::camera::Camera;
use crate::projection::{Size, TILE_SIZE, project};
use crate::tiles::{Shade, TILE_MAX_ZOOM, TileKey, TileLayer};

/// A tile and the square it fills, in pixels from the map's top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedTile {
    pub key: TileKey,
    pub left: f64,
    pub top: f64,
    /// The side of the square.
    pub size: f64,
}

/// The whole zoom whose tiles a camera at `zoom` draws.
pub fn tile_zoom(zoom: f64) -> u8 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=TILE_MAX_ZOOM first"
    )]
    let whole = zoom.round().clamp(0.0, f64::from(TILE_MAX_ZOOM)) as u8;
    whole
}

/// Every tile a map of `size` shows through `camera`, base layer first and then the place names, in the theme's
/// `shade`.
pub fn tiles_in_view(camera: &Camera, size: Size, shade: Shade) -> Vec<PlacedTile> {
    let zoom = tile_zoom(camera.zoom);
    let scale = 2f64.powf(camera.zoom - f64::from(zoom));
    let (cx, cy) = project(
        camera.centre.latitude,
        camera.centre.longitude,
        f64::from(zoom),
    );
    let (left, top) = (
        cx - size.width / 2.0 / scale,
        cy - size.height / 2.0 / scale,
    );
    let (right, bottom) = (
        cx + size.width / 2.0 / scale,
        cy + size.height / 2.0 / scale,
    );
    let count = 1_i64 << zoom;
    let columns = cell(left)..=cell(right);
    let rows = cell(top).max(0)..=cell(bottom).min(count - 1);
    let mut placed = Vec::new();
    for layer in TileLayer::for_shade(shade) {
        for row in rows.clone() {
            for column in columns.clone() {
                let key = TileKey::new(layer, zoom, wrapped(column, count), wrapped(row, count));
                placed.push(PlacedTile {
                    key,
                    left: (column as f64 * TILE_SIZE - left) * scale,
                    top: (row as f64 * TILE_SIZE - top) * scale,
                    size: TILE_SIZE * scale,
                });
            }
        }
    }
    placed
}

/// The tile column or row a pixel is in.
fn cell(pixel: f64) -> i64 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a pixel of a zoom up to 16 is far inside an i64"
    )]
    let at = (pixel / TILE_SIZE).floor() as i64;
    at
}

/// `at` brought into the grid of `count` tiles: the world repeats east and west.
fn wrapped(at: i64, count: i64) -> u32 {
    u32::try_from(at.rem_euclid(count)).unwrap_or(u32::MAX)
}
