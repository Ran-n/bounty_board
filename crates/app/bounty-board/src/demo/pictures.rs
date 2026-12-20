/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:20.253458
+ Revised: 	2026/12/20 13:05:18.554112
*/

//! The made-up pictures: plain PNG files in the data folder, where the real ones are kept, and map tiles drawn as
//! they are asked for. One address always gives one colour, so a test finds a picture on the screen.

use super::outside::Noted;
use bounty_board_core::pictures::{PictureError, PictureFiles, PictureReader};
use bounty_board_map::{Shade, Tile, TileError, TileKey, TileLayer, TileSource};
use image::{ImageFormat, Rgba, RgbaImage};
use std::{io::Cursor, path::PathBuf};

const PICTURE_SIDE: u32 = 240;
const TILE_SIDE: u32 = 256;

/// The colour of the picture at `url`: never near black or white, so it stands out in either look.
pub fn colour_of(url: &str) -> [u8; 3] {
    let mixed = url.bytes().fold(0x811c_9dc5_u32, |mixed, byte| {
        (mixed ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    let [a, b, c, _] = mixed.to_le_bytes();
    [a, b, c].map(|part| 60 + part % 140)
}

/// Picture files that nobody downloads: each is drawn.
pub struct Drawn {
    folder: PathBuf,
}

impl Drawn {
    pub fn in_folder(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn path(&self, url: &str) -> PathBuf {
        let letters = url.chars();
        let name: String = letters
            .map(|letter| {
                if letter.is_alphanumeric() {
                    letter
                } else {
                    '_'
                }
            })
            .collect();
        self.folder.join(format!("{name}.png"))
    }

    fn draw(&self, url: &str) -> image::ImageResult<()> {
        std::fs::create_dir_all(&self.folder)?;
        picture(url).save(self.path(url))
    }
}

/// The picture at `url`.
fn picture(url: &str) -> RgbaImage {
    let [red, green, blue] = colour_of(url);
    RgbaImage::from_pixel(PICTURE_SIDE, PICTURE_SIDE, Rgba([red, green, blue, 255]))
}

/// The same pictures read from their addresses, and kept nowhere.
pub struct ReadDrawn;

impl PictureReader for Noted<ReadDrawn> {
    fn read(&self, url: &str) -> Result<Vec<u8>, PictureError> {
        self.note(url);
        let mut bytes = Cursor::new(Vec::new());
        let written = picture(url).write_to(&mut bytes, ImageFormat::Png);
        written.map_err(|error| PictureError(error.to_string()))?;
        Ok(bytes.into_inner())
    }
}

impl PictureFiles for Noted<Drawn> {
    fn has(&self, url: &str) -> bool {
        self.inner.path(url).is_file()
    }

    fn download(&self, url: &str) -> Result<(), PictureError> {
        let drawn = self.note(url).draw(url);
        drawn.map_err(|error| PictureError(error.to_string()))
    }

    fn local_path(&self, url: &str) -> Option<PathBuf> {
        Some(self.inner.path(url)).filter(|path| path.is_file())
    }
}

/// A map of plain squares, two shades by turns; nothing is written over it.
pub struct DrawnTiles;

impl TileSource for DrawnTiles {
    fn tile(&self, key: TileKey) -> Result<Tile, TileError> {
        if !key.in_range() {
            return Err(TileError::OutOfRange(key));
        }
        let odd = (key.x + key.y) % 2 == 1;
        let pixel: [u8; 4] = match key.layer {
            TileLayer::Reference(_) => [0, 0, 0, 0],
            TileLayer::Base(Shade::Light) if odd => [222, 222, 218, 255],
            TileLayer::Base(Shade::Light) => [232, 232, 228, 255],
            TileLayer::Base(Shade::Dark) if odd => [44, 46, 50, 255],
            TileLayer::Base(Shade::Dark) => [52, 54, 58, 255],
        };
        let pixels = (TILE_SIDE * TILE_SIDE) as usize;
        Ok(Tile {
            width: TILE_SIDE,
            height: TILE_SIDE,
            rgba: pixel.repeat(pixels),
        })
    }
}
