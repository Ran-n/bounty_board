/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:23.411163
+ Revised: 	2026/12/20 01:11:43.934463
*/

//! `test_photos.py`: the app's saved WebP copy (product or prize), or the picture fetched when there is none yet,
//! made into a JPEG Telegram shows as a photo, with the real picture files.

use crate::photos::{MAX_SIDE, PhotoSource, SavedPhotos};
use bounty_board_alerts::NotifyError;
use bounty_board_core::pictures::{PictureError, PictureFiles};
use bounty_board_http::Client;
use bounty_board_http::testing::{Reply, Server};
use bounty_board_pictures::{HttpPictureFiles, Limits};
use image::codecs::webp::WebPEncoder;
use image::{ExtendedColorType, ImageFormat, RgbaImage};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) const URL: &str = "http://x.test/products/op18/img_item01.webp?_=abc";

/// A WebP of `size`, all `colour`.
pub(super) fn webp((width, height): (u32, u32), colour: [u8; 4]) -> Vec<u8> {
    let picture = RgbaImage::from_pixel(width, height, image::Rgba(colour));
    let mut out = Vec::new();
    WebPEncoder::new_lossless(&mut out)
        .encode(picture.as_raw(), width, height, ExtendedColorType::Rgba8)
        .expect("a WebP");
    out
}

fn red() -> Reply {
    Reply::new(200, webp((40, 30), [200, 0, 0, 255]))
}

/// The product and prize picture folders under `dir`.
pub(super) fn folders(dir: &Path, client: &Client) -> Vec<Arc<HttpPictureFiles>> {
    ["product_pictures", "prize_pictures"]
        .into_iter()
        .map(|name| Arc::new(HttpPictureFiles::new(dir.join(name), client.clone())))
        .collect()
}

pub(super) fn as_saved(folders: &[Arc<HttpPictureFiles>]) -> Vec<Arc<dyn PictureFiles>> {
    folders
        .iter()
        .map(|f| Arc::clone(f) as Arc<dyn PictureFiles>)
        .collect()
}

fn opened(jpeg: &[u8]) -> image::DynamicImage {
    assert_eq!(image::guess_format(jpeg).unwrap(), ImageFormat::Jpeg);
    image::load_from_memory(jpeg).unwrap()
}

#[test]
fn test_a_saved_webp_in_either_folder_becomes_a_jpeg_without_fetching_again() {
    for folder in [0, 1] {
        let server = Server::start(|_| red());
        let dir = tempfile::tempdir().unwrap();
        let client = server.proxied();
        let folders = folders(dir.path(), &client);
        folders[folder].download(URL).unwrap();
        let picture = opened(
            &SavedPhotos::new(as_saved(&folders), client)
                .jpeg(URL)
                .unwrap(),
        );
        assert_eq!((picture.width(), picture.height()), (40, 30));
        assert_eq!(picture.color(), image::ColorType::Rgb8);
        assert_eq!(server.requests().len(), 1);
    }
}

#[test]
fn test_a_picture_not_saved_yet_is_fetched_but_not_filed_anywhere() {
    let server = Server::start(|_| red());
    let dir = tempfile::tempdir().unwrap();
    let client = server.proxied();
    let folders = folders(dir.path(), &client);
    opened(
        &SavedPhotos::new(as_saved(&folders), client)
            .jpeg(URL)
            .unwrap(),
    );
    assert!(!folders.iter().any(|f| f.has(URL)));
}

#[test]
fn test_transparency_turns_white_and_big_pictures_shrink() {
    let server = Server::start(|_| Reply::new(200, webp((MAX_SIDE * 2, 100), [0, 0, 0, 0])));
    let dir = tempfile::tempdir().unwrap();
    let client = server.proxied();
    let picture = opened(
        &SavedPhotos::new(as_saved(&folders(dir.path(), &client)), client)
            .jpeg(URL)
            .unwrap(),
    );
    assert_eq!((picture.width(), picture.height()), (MAX_SIDE, 50));
    assert!(picture.to_rgb8().get_pixel(5, 5).0.iter().all(|c| *c > 240));
}

#[test]
fn test_a_picture_that_cant_be_had_or_read_is_a_notify_error() {
    let answers: [Reply; 2] = [
        Reply::new(404, Vec::new()),
        Reply::new(200, b"not a picture"),
    ];
    for answer in answers {
        let server = Server::start(move |_| answer.clone());
        let dir = tempfile::tempdir().unwrap();
        let client = server.proxied();
        let NotifyError(shown) = SavedPhotos::new(as_saved(&folders(dir.path(), &client)), client)
            .jpeg(URL)
            .unwrap_err();
        assert!(shown.contains("picture"), "{shown}");
    }
}

/// A picture folder that has a copy of every address, at one path (Python's `_SavedAt`).
pub(super) struct SavedAt(pub(super) PathBuf);

impl PictureFiles for SavedAt {
    fn has(&self, _url: &str) -> bool {
        true
    }

    fn download(&self, _url: &str) -> Result<(), PictureError> {
        Ok(())
    }

    fn local_path(&self, _url: &str) -> Option<PathBuf> {
        Some(self.0.clone())
    }
}

#[test]
fn regression_a_decompression_bomb_is_a_notify_error_not_a_crash() {
    // PIL's DecompressionBombError is not an OSError and used to escape from jpeg().
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("saved.webp");
    std::fs::write(&path, webp((40, 30), [1, 2, 3, 255])).unwrap();
    let limits = Limits {
        max_pixels: 2,
        ..Limits::default()
    };
    let photos = SavedPhotos::new(
        vec![Arc::new(SavedAt(path))],
        bounty_board_http::testing::direct(),
    )
    .with_limits(limits);
    let NotifyError(shown) = photos.jpeg(URL).unwrap_err();
    assert!(shown.contains("picture"), "{shown}");
}

#[test]
fn regression_a_fetched_challenge_page_is_a_notify_error() {
    // The fetch used to hand any 2xx body on; it is now checked to be a picture and capped in size.
    let server = Server::start(|_| Reply::new(200, b"<html>Just a moment</html>"));
    let dir = tempfile::tempdir().unwrap();
    let client = server.proxied();
    let NotifyError(shown) = SavedPhotos::new(as_saved(&folders(dir.path(), &client)), client)
        .jpeg(URL)
        .unwrap_err();
    assert!(shown.contains("downloaded"), "{shown}");
}
