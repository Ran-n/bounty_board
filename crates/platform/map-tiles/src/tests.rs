/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:34.686917
+ Revised: 	2026/12/22 15:40:15.256840
*/

//! The map tiles' tests, against a local tile server on 127.0.0.1: addresses (`addresses`),
//! fetching and decoding (`fetch`), and the disk cache (`cache`).

mod addresses;
mod cache;
mod fetch;
mod tidy;

use crate::EsriTiles;
use bounty_board_http::testing::{Server, direct};
use bounty_board_map::{Shade, TileKey, TileLayer};
use std::io::Cursor;

/// Where Esri's services are on a server.
const CANVAS: &str = "/ArcGIS/rest/services/Canvas";

/// The address the services are at on `server`.
fn base(server: &Server) -> String {
    server.url(CANVAS)
}

/// Tiles from `base`, kept in `dir`.
fn tiles(base: &str, dir: &std::path::Path) -> EsriTiles {
    EsriTiles::new(dir, direct()).with_base(base)
}

/// A light base tile.
fn light(zoom: u8, x: u32, y: u32) -> TileKey {
    TileKey::new(TileLayer::Base(Shade::Light), zoom, x, y)
}

/// A `width` × `height` picture of one colour in `format`.
fn picture(format: image::ImageFormat, (width, height): (u32, u32), colour: [u8; 3]) -> Vec<u8> {
    let pixels = image::RgbImage::from_pixel(width, height, image::Rgb(colour));
    let mut bytes = Cursor::new(Vec::new());
    pixels
        .write_to(&mut bytes, format)
        .expect("the picture encodes");
    bytes.into_inner()
}

fn png(colour: [u8; 3]) -> Vec<u8> {
    picture(image::ImageFormat::Png, (4, 2), colour)
}

fn jpeg(colour: [u8; 3]) -> Vec<u8> {
    picture(image::ImageFormat::Jpeg, (8, 8), colour)
}
