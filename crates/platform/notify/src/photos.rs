/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:22.529354
+ Revised: 	2026/12/16 01:05:19.682447
*/

//! Pictures as Telegram takes them. The official site serves WebP, which Telegram won't reliably fetch and show as
//! a photo by its address, so the app uploads a JPEG made from its own saved copy (product or prize pictures). A
//! picture with no copy yet (it is saved after the check that found it) is fetched for the upload alone, leaving
//! the saving to its own folder's lookup.

use bounty_board_alerts::NotifyError;
use bounty_board_core::pictures::PictureFiles;
use bounty_board_http::Client;
use bounty_board_pictures::{Limits, fetch_picture};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageReader, RgbImage};
use std::io::Cursor;
use std::sync::Arc;

mod plain;

pub use plain::plain;

const TARGET: &str = "bounty_board::notify::photos";

/// The JPEG's quality.
pub const QUALITY: u8 = 90;

/// What the log shows for a picture address that can't be read.
pub const BAD_ADDRESS: &str = "<bad address>";

/// Telegram shrinks bigger photos anyway; capping here keeps uploads small.
pub const MAX_SIDE: u32 = 2560;

/// A picture as JPEG bytes, for a photo upload.
pub trait PhotoSource: Send + Sync {
    /// The picture at `url` as JPEG bytes; a [`NotifyError`] when it can't be had or read.
    fn jpeg(&self, url: &str) -> Result<Vec<u8>, NotifyError>;
}

/// JPEGs from the saved pictures, or fetched when there's no copy.
pub struct SavedPhotos {
    saved: Vec<Arc<dyn PictureFiles>>,
    client: Client,
    limits: Limits,
}

impl SavedPhotos {
    /// `saved` are the folders of saved pictures, looked in in order.
    pub fn new(saved: Vec<Arc<dyn PictureFiles>>, client: Client) -> Self {
        Self {
            saved,
            client,
            limits: Limits::default(),
        }
    }

    /// The same photos, fetched and read within `limits`.
    pub fn with_limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }

    /// The saved copy's bytes, or the picture fetched.
    fn bytes(&self, url: &str) -> Result<Vec<u8>, NotifyError> {
        let Some(path) = self.saved.iter().find_map(|files| files.local_path(url)) else {
            return fetch_picture(&self.client, url, &self.limits).map_err(|error| {
                tracing::warn!(target: TARGET, "picture {} unavailable: {error}", plain(url));
                NotifyError(bounty_board_i18n::t("notify.photo.unavailable"))
            });
        };
        std::fs::read(&path).map_err(|error| unreadable(url, &error))
    }
}

impl PhotoSource for SavedPhotos {
    fn jpeg(&self, url: &str) -> Result<Vec<u8>, NotifyError> {
        let bytes = self.bytes(url)?;
        let picture =
            decode(&bytes, self.limits.max_pixels).map_err(|why| unreadable(url, &why))?;
        let picture = if picture.width() > MAX_SIDE || picture.height() > MAX_SIDE {
            picture.resize(MAX_SIDE, MAX_SIDE, FilterType::Lanczos3)
        } else {
            picture
        };
        let mut out = Vec::new();
        JpegEncoder::new_with_quality(&mut out, QUALITY)
            .encode_image(&on_white(&picture))
            .map_err(|error| unreadable(url, &error))?;
        tracing::debug!(target: TARGET, "picture {} made into a {}-byte JPEG", plain(url), out.len());
        Ok(out)
    }
}

fn unreadable(url: &str, why: &dyn std::fmt::Display) -> NotifyError {
    tracing::warn!(target: TARGET, "picture {} unreadable: {why}", plain(url));
    NotifyError(bounty_board_i18n::t("notify.photo.unreadable"))
}

/// The picture in `bytes`, refused when it has more than twice `max_pixels` pixels (a decompression bomb, as PIL
/// refuses it) before its pixels are read.
fn decode(bytes: &[u8], max_pixels: u64) -> Result<DynamicImage, String> {
    let reader = || ImageReader::new(Cursor::new(bytes)).with_guessed_format();
    let (width, height) = reader()
        .map_err(|error| error.to_string())?
        .into_dimensions()
        .map_err(|error| error.to_string())?;
    let pixels = u64::from(width) * u64::from(height);
    if pixels > max_pixels.saturating_mul(2) {
        return Err(format!(
            "{pixels} pixels: over the limit of {max_pixels} (a decompression bomb?)"
        ));
    }
    reader()
        .map_err(|error| error.to_string())?
        .decode()
        .map_err(|error| error.to_string())
}

/// JPEG has no transparency: transparent parts become white rather than black.
fn on_white(picture: &DynamicImage) -> DynamicImage {
    let rgba = picture.to_rgba8();
    let flat = RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let over = |c: u8| {
            let mixed = (u16::from(c) * u16::from(a) + 255 * (255 - u16::from(a)) + 127) / 255;
            u8::try_from(mixed).unwrap_or(u8::MAX)
        };
        image::Rgb([over(r), over(g), over(b)])
    });
    DynamicImage::ImageRgb8(flat)
}
