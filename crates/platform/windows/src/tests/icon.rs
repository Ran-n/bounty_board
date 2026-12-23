/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:53.051865
+ Revised: 	2026/12/16 00:37:09.738389
*/

//! The app and tray icons (`tests/adapters/windows/test_windows.py`, the icon cases), held pixel for pixel to the
//! Python drawing by `goldens/icon.json`.

use crate::icon::{EXTRA, ICO, SMALL, TRAY, decode, frames, icon, tray, tray_icon};
use serde_json::Value;

const ICON_GOLDEN: &str = include_str!("../../goldens/icon.json");

fn golden() -> Value {
    serde_json::from_str(ICON_GOLDEN).unwrap()
}

fn hash(image: &image::RgbaImage) -> String {
    blake3::hash(image.as_raw()).to_hex().to_string()
}

/// The drawing at `size`, which the Python app's tests draw.
fn drawn(size: u32) -> image::RgbaImage {
    icon(size).unwrap_or_else(|| panic!("{size} px is drawn"))
}

fn tray_drawn(size: u32) -> image::RgbaImage {
    tray_icon(size).unwrap_or_else(|| panic!("the tray is drawn at {size} px"))
}

#[test]
fn test_icon_drawing() {
    let image = drawn(32);
    assert_eq!(image.dimensions(), (32, 32));
    assert_eq!(image.get_pixel(16, 16)[3], 255);
    assert!(!ICO.is_empty() && frames(ICO).unwrap().len() == 7);
}

#[test]
fn test_icon_draws_every_ico_size_with_an_opaque_centre() {
    for size in [256, 128, 96, 64, 48, 32, 24, 16] {
        let image = drawn(size);
        assert_eq!(image.dimensions(), (size, size));
        assert_eq!(image.get_pixel(size / 2, size / 2)[3], 255, "{size}");
        assert!(
            image.get_pixel(0, size - 1)[3] < 255,
            "{size}: the corners stay transparent around the poster"
        );
    }
}

#[test]
fn test_tray_icon_is_the_simplified_design_at_any_size() {
    assert_eq!(tray().dimensions(), (TRAY, TRAY));
    assert_eq!(tray().as_raw(), tray_drawn(TRAY).as_raw());
    assert_ne!(
        tray_drawn(32).as_raw(),
        drawn(32).as_raw(),
        "no bones or pin, unlike the 32 px window frame"
    );
    assert_eq!(tray_drawn(16).as_raw(), drawn(16).as_raw());
    assert_eq!(tray_drawn(SMALL).as_raw(), drawn(SMALL).as_raw());
}

#[test]
fn test_icon_is_the_same_on_every_run() {
    assert_eq!(drawn(128).as_raw(), drawn(128).as_raw());
}

#[test]
fn golden_every_frame_is_the_python_drawing() {
    let golden = golden();
    for frame in frames(ICO).unwrap() {
        let image = decode(ICO, &frame).unwrap();
        assert_eq!(image.dimensions(), (frame.size, frame.size));
        let expected = &golden["icon"][frame.size.to_string()];
        assert_eq!(hash(&image), *expected, "{} px", frame.size);
        assert_eq!(hash(&drawn(frame.size)), *expected, "{} px", frame.size);
    }
    for size in [TRAY, SMALL, 16] {
        let expected = &golden["tray"][size.to_string()];
        assert_eq!(hash(&tray_drawn(size)), *expected, "tray, {size} px");
    }
    let extra = drawn(EXTRA);
    assert_eq!(extra.dimensions(), (EXTRA, EXTRA));
    assert_eq!(hash(&extra), golden["icon"][EXTRA.to_string()], "96 px");
}

#[test]
fn unit_what_isnt_an_ico_has_no_frames() {
    assert_eq!(frames(b""), None);
    assert_eq!(frames(b"\x89PNG\r\n\x1a\n...."), None);
    let mut cut = ICO[..6 + 16].to_vec();
    cut[4] = 1;
    assert_eq!(frames(&cut), None, "a frame whose image is past the end");
}

#[test]
fn unit_a_size_the_python_app_never_drew_has_no_icon() {
    // No scaled copy that would differ from the Python drawing: only the drawn sizes exist.
    for size in [0, 1, 20, 40, 100, 512] {
        assert!(icon(size).is_none(), "{size} px");
    }
    for size in [0, 20, 48, 64, 96, 256] {
        assert!(tray_icon(size).is_none(), "tray, {size} px");
    }
}
