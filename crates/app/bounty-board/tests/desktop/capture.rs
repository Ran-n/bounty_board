/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.805821
+ Revised: 	2026/12/15 10:34:28.933079
*/

//! Capturing the window's client area with `PrintWindow` (it works while the window is cloaked or covered), and
//! comparing it with a reviewed baseline.

use image::RgbImage;
use std::{
    path::Path,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, HBITMAP, HDC, ReleaseDC,
        SelectObject,
    },
    Storage::Xps::PrintWindow,
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::GetClientRect},
};

/// `PW_CLIENTONLY | PW_RENDERFULLCONTENT`: the client area, as DWM composes it.
const CLIENT_AS_COMPOSED: u32 = 3;
/// Set to `1` to write the captures as the new baselines (then review them before keeping them).
pub const UPDATE_ENV: &str = "BOUNTY_BOARD_UPDATE_BASELINES";

fn client_size(window: HWND) -> (u32, u32) {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: a window handle the app owns; `rect` outlives the call.
    unsafe { GetClientRect(window, &raw mut rect) };
    let width = u32::try_from(rect.right - rect.left).unwrap_or(0);
    let height = u32::try_from(rect.bottom - rect.top).unwrap_or(0);
    (width, height)
}

/// The window's scale, as the dots per inch it is drawn at.
pub fn dpi(window: HWND) -> u32 {
    // SAFETY: a window handle the app owns.
    unsafe { GetDpiForWindow(window) }
}

/// A bitmap the window is printed into, freed when dropped.
struct Surface {
    window: HWND,
    source: HDC,
    memory: HDC,
    bitmap: HBITMAP,
}

impl Surface {
    fn new(window: HWND, width: i32, height: i32) -> Self {
        // SAFETY: a window handle the app owns; every handle made here is freed in `drop`.
        unsafe {
            let source = GetDC(window);
            let memory = CreateCompatibleDC(source);
            let bitmap = CreateCompatibleBitmap(source, width, height);
            Self {
                window,
                source,
                memory,
                bitmap,
            }
        }
    }

    /// Print the window into the bitmap; whether Windows did.
    fn print(&self) -> bool {
        // SAFETY: handles of this surface; the previous object is put back before the bitmap is read.
        unsafe {
            let previous = SelectObject(self.memory, self.bitmap);
            let printed = PrintWindow(self.window, self.memory, CLIENT_AS_COMPOSED);
            SelectObject(self.memory, previous);
            printed != 0
        }
    }

    /// The bitmap's pixels, top row first, as BGRA.
    fn bgra(&self, width: i32, height: i32) -> Vec<u8> {
        let rows = u32::try_from(height).expect("a window size");
        let mut pixels = vec![0u8; usize::try_from(width * height * 4).expect("a window size")];
        // SAFETY: a zeroed BITMAPINFO is valid; the buffer holds every row asked for.
        let lines = unsafe {
            let mut information: BITMAPINFO = std::mem::zeroed();
            information.bmiHeader.biSize =
                u32::try_from(size_of::<BITMAPINFOHEADER>()).expect("small");
            information.bmiHeader.biWidth = width;
            information.bmiHeader.biHeight = -height;
            information.bmiHeader.biPlanes = 1;
            information.bmiHeader.biBitCount = 32;
            information.bmiHeader.biCompression = BI_RGB;
            let buffer = pixels.as_mut_ptr().cast();
            GetDIBits(
                self.source,
                self.bitmap,
                0,
                rows,
                buffer,
                &raw mut information,
                DIB_RGB_COLORS,
            )
        };
        assert_eq!(lines, height, "GetDIBits copied every row");
        pixels
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: the handles `new` made, each freed once.
        unsafe {
            DeleteObject(self.bitmap);
            DeleteDC(self.memory);
            ReleaseDC(self.window, self.source);
        }
    }
}

/// The client area as it is now.
pub fn capture(window: HWND) -> RgbImage {
    let (width, height) = client_size(window);
    assert!(width > 0 && height > 0, "the window has no client area yet");
    let (w, h) = (
        i32::try_from(width).expect("a size"),
        i32::try_from(height).expect("a size"),
    );
    let surface = Surface::new(window, w, h);
    assert!(surface.print(), "PrintWindow failed");
    let rgb = surface
        .bgra(w, h)
        .chunks_exact(4)
        .flat_map(|p| [p[2], p[1], p[0]])
        .collect();
    RgbImage::from_raw(width, height, rgb).expect("a full buffer")
}

/// A capture once two in a row match: the first frame is drawn.
pub fn settled(window: HWND) -> RgbImage {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut previous = capture(window);
    loop {
        std::thread::sleep(Duration::from_millis(250));
        let current = capture(window);
        if current == previous && !blank(&current) {
            return current;
        }
        assert!(Instant::now() < deadline, "the window never settled");
        previous = current;
    }
}

fn blank(image: &RgbImage) -> bool {
    image.pixels().all(|pixel| pixel.0 == [0, 0, 0])
}

/// The share of pixels that differ by more than `tolerance` in any channel.
pub fn differing(a: &RgbImage, b: &RgbImage, tolerance: u8) -> f64 {
    let different = a
        .pixels()
        .zip(b.pixels())
        .filter(|(x, y)| x.0.iter().zip(y.0).any(|(p, q)| p.abs_diff(q) > tolerance))
        .count();
    different as f64 / f64::from(a.width() * a.height())
}

/// Compare `image` with the baseline at `path`: a missing one, or any run with [`UPDATE_ENV`] set, writes it
/// (and fails, unless updating) so it is reviewed before it is kept.
pub fn assert_matches(image: &RgbImage, path: &Path) {
    let updating = std::env::var(UPDATE_ENV).is_ok_and(|value| value == "1");
    if updating || !path.exists() {
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the baseline folder");
        image.save(path).expect("the baseline is written");
        assert!(
            updating,
            "new baseline written to {}: review it, then run again",
            path.display()
        );
        return;
    }
    let baseline = image::open(path).expect("the baseline reads").into_rgb8();
    assert_eq!(
        baseline.dimensions(),
        image.dimensions(),
        "{}",
        path.display()
    );
    let share = differing(&baseline, image, 8);
    if share > 0.001 {
        let seen = path.with_extension("actual.png");
        image.save(&seen).expect("the capture is written");
        panic!(
            "{:.3}% of pixels differ from {}; the capture is {}",
            share * 100.0,
            path.display(),
            seen.display()
        );
    }
}
