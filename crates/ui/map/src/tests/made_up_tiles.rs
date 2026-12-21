/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.816747
+ Revised: 	2026/12/21 02:55:59.078348
*/

//! Tiles of the tests' own making, never Esri's.

use bounty_board_map::{Shade, Tile, TileError, TileKey, TileLayer, TileSource};
use std::sync::{
    Mutex, PoisonError,
    atomic::{AtomicBool, Ordering},
};

/// Tiles of the tests' own making: a soft wash that runs on across tiles (so no seam shows), a little warmer in red
/// than in blue (so a swap of the two would show), and a small mark for the place names. They fail when told.
#[derive(Default)]
pub struct MadeUpTiles {
    pub down: AtomicBool,
    pub asked: Mutex<Vec<TileKey>>,
}

impl MadeUpTiles {
    /// No tile comes from now on.
    pub fn fail(&self) {
        self.down.store(true, Ordering::Release);
    }

    /// Tiles come again.
    pub fn recover(&self) {
        self.down.store(false, Ordering::Release);
    }

    pub fn asked(&self) -> Vec<TileKey> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// One pixel of the wash at (`x`, `y`) of the world at its zoom.
fn wash(shade: Shade, x: u64, y: u64) -> [u8; 4] {
    let wave = u8::try_from((x / 4 + y / 4) % 24).unwrap_or(0);
    match shade {
        Shade::Dark => [44 + wave / 2, 46 + wave / 2, 40 + wave / 3, 255],
        Shade::Light => [226 + wave / 2, 222 + wave / 2, 212 + wave / 3, 255],
    }
}

/// One pixel of the place names: a small mark in the tile's middle, see-through elsewhere.
fn names(shade: Shade, row: u64, column: u64) -> [u8; 4] {
    let mark = (124..132).contains(&row) && (120..136).contains(&column);
    let ink = match shade {
        Shade::Dark => 150,
        Shade::Light => 110,
    };
    if mark {
        [ink, ink, ink, 255]
    } else {
        [0, 0, 0, 0]
    }
}

/// The pixel at (`row`, `column`) of the tile `key`.
fn pixel(key: TileKey, row: u64, column: u64) -> [u8; 4] {
    match key.layer {
        TileLayer::Base(shade) => wash(
            shade,
            u64::from(key.x) * 256 + column,
            u64::from(key.y) * 256 + row,
        ),
        TileLayer::Reference(shade) => names(shade, row, column),
    }
}

impl TileSource for MadeUpTiles {
    fn tile(&self, key: TileKey) -> Result<Tile, TileError> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(key);
        if self.down.load(Ordering::Acquire) {
            return Err(TileError::Unavailable("made-up outage".to_owned()));
        }
        let mut rgba = Vec::with_capacity(256 * 256 * 4);
        for row in 0..256_u64 {
            for column in 0..256_u64 {
                rgba.extend_from_slice(&pixel(key, row, column));
            }
        }
        Ok(Tile {
            width: 256,
            height: 256,
            rgba,
        })
    }
}
