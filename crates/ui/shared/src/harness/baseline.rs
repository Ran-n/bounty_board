/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.130014
+ Revised: 	2026/12/23 19:11:55.795064
*/

//! Comparing a capture with its reviewed baseline.

use image::{Rgb, RgbImage};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Set to `1` to write the captures as the new baselines (then look at each before keeping it).
pub const UPDATE_ENV: &str = "BOUNTY_BOARD_UPDATE_BASELINES";
/// How far one colour channel of a pixel may be off: drivers round gradients and text edges apart.
const CHANNEL_TOLERANCE: u8 = 8;
/// How many pixels may be further off than that: a moved icon or a changed letter is more.
const PIXELS_TOLERATED: usize = 60;
/// How long a capture that differs is taken again: a busy computer may go on showing the frame before for a while after
/// the window has handed over the new one, and stand still at it.
const LATE: Duration = Duration::from_secs(3);

/// `<crate>/tests/baselines/<name>@96dpi.png`; `crate_folder` is the calling test's `env!("CARGO_MANIFEST_DIR")`.
/// Every baseline is at 100 % scale ([`super::App`] refuses any other), which the name says.
pub fn path(crate_folder: &str, name: &str) -> PathBuf {
    Path::new(crate_folder)
        .join("tests")
        .join("baselines")
        .join(format!("{name}@96dpi.png"))
}

/// Compare what `picture` takes with the baseline at `path`: a missing one, or any run with [`UPDATE_ENV`] set, writes
/// it (and fails, unless updating) so it is reviewed before it is kept. One that differs is taken anew for up to
/// [`LATE`], and the last is then saved beside it as `….actual.png`.
pub fn assert_matches(picture: impl Fn() -> RgbImage, path: &Path) {
    let mut image = picture();
    let updating = std::env::var(UPDATE_ENV).is_ok_and(|value| value == "1");
    if updating || !path.exists() {
        write_new(&image, path);
        assert!(
            updating,
            "new baseline written to {}: look at it, then run again",
            path.display()
        );
        return;
    }
    let baseline = image::open(path).expect("the baseline reads").into_rgb8();
    let started = Instant::now();
    let problem = loop {
        let Some(problem) = difference(&baseline, &image) else {
            return;
        };
        if started.elapsed() >= LATE {
            break problem;
        }
        image = picture();
    };
    let seen = path.with_extension("actual.png");
    image.save(&seen).expect("the capture is written");
    panic!(
        "{problem}: {}; the capture is {}",
        path.display(),
        seen.display()
    );
}

fn write_new(image: &RgbImage, path: &Path) {
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the baseline folder");
    image.save(path).expect("the baseline is written");
}

/// What sets `image` apart from `baseline`, in words; `None` when it is within the tolerances.
fn difference(baseline: &RgbImage, image: &RgbImage) -> Option<String> {
    if baseline.dimensions() != image.dimensions() {
        let (now, then) = (image.dimensions(), baseline.dimensions());
        return Some(format!("{now:?} pixels now, {then:?} in the baseline"));
    }
    let off = |a: &Rgb<u8>, b: &Rgb<u8>| {
        let mut channels = a.0.iter().zip(b.0);
        channels.any(|(x, y)| x.abs_diff(y) > CHANNEL_TOLERANCE)
    };
    let pairs = baseline.pixels().zip(image.pixels());
    let changed = pairs.filter(|(a, b)| off(a, b)).count();
    (changed > PIXELS_TOLERATED).then(|| format!("{changed} pixels differ"))
}

#[cfg(test)]
mod tests {
    use super::{PIXELS_TOLERATED, difference};
    use image::{Rgb, RgbImage};

    fn with_changed(pixels: usize, by: u8) -> RgbImage {
        let mut image = RgbImage::from_pixel(100, 100, Rgb([40, 40, 40]));
        for pixel in image.pixels_mut().take(pixels) {
            *pixel = Rgb([40, 40 + by, 40]);
        }
        image
    }

    #[test]
    fn unit_a_capture_is_within_both_tolerances_or_is_told_apart() {
        let baseline = with_changed(0, 0);
        assert_eq!(difference(&baseline, &with_changed(10_000, 8)), None);
        assert_eq!(
            difference(&baseline, &with_changed(PIXELS_TOLERATED, 200)),
            None
        );
        let over = difference(&baseline, &with_changed(PIXELS_TOLERATED + 1, 9));
        assert!(over.is_some_and(|text| text.contains("61 pixels differ")));
        let resized = RgbImage::new(100, 99);
        assert!(difference(&baseline, &resized).is_some_and(|text| text.contains("(100, 99)")));
    }
}
