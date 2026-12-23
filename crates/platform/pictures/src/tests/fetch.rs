/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:22.983399
+ Revised: 	2026/12/23 15:00:23.704956
*/

//! Which answers are pictures, and how a picture that can't be decoded is named, as PIL named it.

use super::files::{URL, host, png};
use crate::fetch::{Limits, fetch_picture, icon_entries, kind_of, webp_complete};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::pictures::PictureError;
use bounty_board_http::testing::Reply;
use image::error::{
    ImageFormatHint, LimitError, LimitErrorKind, UnsupportedError, UnsupportedErrorKind,
};
use image::{ImageError, ImageFormat};
use std::collections::BTreeMap;

#[test]
fn unit_decoding_failures_are_named_as_pil_named_them() {
    let unsupported = UnsupportedError::from_format_and_kind(
        ImageFormatHint::Exact(ImageFormat::Png),
        UnsupportedErrorKind::Color(image::ExtendedColorType::Unknown(3)),
    );
    let too_big = LimitError::from_kind(LimitErrorKind::InsufficientMemory);
    let failures = [
        (
            ImageError::Unsupported(unsupported),
            "UnidentifiedImageError",
        ),
        (ImageError::Limits(too_big), "DecompressionBombError"),
        (
            ImageError::IoError(std::io::ErrorKind::UnexpectedEof.into()),
            "OSError",
        ),
    ];
    for (error, kind) in failures {
        assert_eq!(kind_of(&error), kind);
    }
}

#[test]
fn unit_the_default_limits_are_the_python_apps() {
    let limits = Limits::default();
    assert_eq!(limits.timeout.as_secs(), 20);
    assert_eq!(limits.deadline.as_secs(), 120);
    assert_eq!(limits.max_bytes, 20 * 1024 * 1024);
    assert_eq!(limits.max_pixels, 89_478_485);
}

const FORMATS: &str = include_str!("../../goldens/formats.json");

/// PIL's verdict on a small picture in each format both read: a BMP or a TIFF prize picture the Python app saved
/// is saved here too. A golden's `warnings` (what PIL warned on a cut-short TIFF) change nothing in its verdict and
/// have no Rust counterpart.
#[test]
fn golden_pictures_in_every_format_pil_reads_are_judged_as_pil_judged_them() {
    let formats: BTreeMap<String, BTreeMap<String, String>> =
        serde_json::from_str(FORMATS).unwrap_or_default();
    assert!(formats.len() >= 49, "{formats:?}");
    let mut wrong = Vec::new();
    for (name, golden) in formats {
        let content = STANDARD
            .decode(&golden["content"])
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let server = host(move || Reply::ok(&content));
        let found = fetch_picture(&server.proxied(), URL, &Limits::default());
        let verdict = found.map_or_else(|error| error.to_string(), |_| "ok".to_owned());
        // an exception the Python app let through is refused as not a picture (docs/design-decisions.md)
        let expected = golden["verdict"].strip_prefix("raises ").map_or_else(
            || golden["verdict"].clone(),
            |kind| format!("not a readable picture ({kind})"),
        );
        if verdict != expected {
            wrong.push(format!("{name}: {verdict} != {expected}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// httpx's `raise_for_status` fails every final answer outside 2xx: a 304 with a picture is no picture.
#[test]
fn regression_a_final_answer_outside_2xx_is_a_picture_error() {
    let server = host(|| Reply::status(304).body(png()));
    let found = fetch_picture(&server.proxied(), URL, &Limits::default());
    assert_eq!(found, Err(PictureError("HTTP 304 Not Modified".to_owned())));
}

/// `platform/http` tried every read again, a picture download too, where the Python app's plain `client.stream`
/// asked once: a passing failure fails the download, and the next lookup tries again.
#[test]
fn regression_a_picture_download_is_asked_once() {
    let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = std::sync::Arc::clone(&asked);
    let server = host(
        move || match counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst) {
            0 => Reply::status(503),
            _ => Reply::ok(png()),
        },
    );
    let (found, logged) = logs_at(tracing::Level::INFO, || {
        fetch_picture(&server.proxied(), URL, &Limits::default())
    });
    let expected = PictureError("HTTP 503 Service Unavailable".to_owned());
    assert_eq!(found, Err(expected));
    assert_eq!(server.requests().len(), 1);
    assert!(!logged.contains("trying again"), "{logged}");
}

/// A redirect with nowhere to go is no picture, named by its status as httpx's `raise_for_status` named it
/// (`HTTP 302 Found`); the HTTP client failed it as a request, in its own words (`Request: the request failed`).
#[test]
fn regression_a_redirect_without_a_location_is_no_picture() {
    let server = host(|| Reply::status(302).body(b"not the picture"));
    let found = fetch_picture(&server.proxied(), URL, &Limits::default());
    assert_eq!(found, Err(PictureError("HTTP 302 Found".to_owned())));
    assert_eq!(server.requests().len(), 1);
}

/// A RIFF container of `declared` bytes holding `chunks`.
fn riff(declared: u32, chunks: &[u8]) -> Vec<u8> {
    [b"RIFF".as_slice(), &declared.to_le_bytes(), b"WEBP", chunks].concat()
}

#[test]
fn unit_a_webp_container_is_whole_when_every_chunk_fits_the_size_it_declares() {
    let odd = [b"VP8X".as_slice(), &3u32.to_le_bytes(), &[1, 2, 3, 0]].concat();
    assert!(webp_complete(&riff(16, &odd)));
    assert!(webp_complete(
        &[riff(16, &odd), b"trailing".to_vec()].concat()
    ));
    // cut short, a chunk past the declared size, a chunk header missing, no size at all
    assert!(!webp_complete(&riff(16, &odd[..10])));
    assert!(!webp_complete(&riff(14, &odd)));
    assert!(!webp_complete(&riff(8, &odd[..4])));
    assert!(!webp_complete(b"RIFF"));
}

/// An icon could name one picture 65,535 times, each decoded: hours of work from a small file.
#[test]
fn regression_an_icon_with_too_many_pictures_is_refused() {
    let icon = |count: u16| {
        let end = 6 + 16 * u32::from(count);
        let mut content = [&[0, 0, 1, 0][..], &count.to_le_bytes()].concat();
        for _ in 0..count {
            content.extend([&[16, 16, 0, 0, 1, 0, 32, 0][..], &1_u32.to_le_bytes()].concat());
            content.extend(end.to_le_bytes());
        }
        content.push(7);
        content
    };
    assert_eq!(icon_entries(&icon(64)).map(|all| all.len()), Some(64));
    assert!(icon_entries(&icon(65)).is_none());
}
