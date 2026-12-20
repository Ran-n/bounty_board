/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.165008
+ Revised: 	2026/12/20 11:59:39.275937
*/

//! The window's inside as DWM composes it, taken with `PrintWindow`: it works while the window is cloaked or covered.

use image::RgbImage;
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Dwm::DwmFlush,
    Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, HBITMAP, HDC, ReleaseDC,
        SelectObject,
    },
    Storage::Xps::PrintWindow,
    UI::WindowsAndMessaging::GetClientRect,
};

/// `PW_CLIENTONLY | PW_RENDERFULLCONTENT`: the client area, as DWM composes it.
const CLIENT_AS_COMPOSED: u32 = 3;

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

/// A capture of what the window shows once it stands still. `presented` waits until the window has handed over the
/// frame with everything posted so far; without it two captures of the frame before would match as well.
pub fn settled(window: HWND, presented: impl Fn()) -> RgbImage {
    let now = || {
        presented();
        composed();
        capture(window)
    };
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut previous = now();
    loop {
        std::thread::sleep(Duration::from_millis(150));
        let current = now();
        if current == previous && !blank(&current) {
            return current;
        }
        assert!(Instant::now() < deadline, "the window never settled");
        previous = current;
    }
}

/// Wait until the system has put what it was handed on the (cloaked) screen.
fn composed() {
    // SAFETY: no arguments; it waits for the system's next pass.
    let flushed = unsafe { DwmFlush() };
    assert!(flushed >= 0, "DwmFlush failed: {flushed:#x}");
}

fn blank(image: &RgbImage) -> bool {
    image.pixels().all(|pixel| pixel.0 == [0, 0, 0])
}
