/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:52.074857
+ Revised: 	2026/12/16 00:37:09.707364
*/

//! The app icon (`adapters/windows/icon.py`): a bold skull and crossbones on a pinned parchment tile.
//!
//! The Python app drew it at run time; its drawing is now `assets/icons/bounty-board.ico`, one frame per size
//! (256, 128, 64, 48, 32, 24 and 16 px), each drawn at its own size so the small ones get the simplified design
//! (no bones, no pin, a bigger skull). The 96 px drawing, no frame of the `.ico` but one of the sizes the Python
//! app's tests draw, is kept beside this crate (`assets/icon-96.png`). Those are the only sizes there are: the
//! Rust app ships the drawings, not the drawing code, so a size the Python app never drew has no icon here
//! (`None`) rather than a scaled copy that would differ from the Python drawing.
//!
//! The tray icon is always the simplified design, since Windows shrinks it to 16-32 px anyway: at 16 and 24 px it
//! is the `.ico`'s frame, and its 32 px drawing, no frame of the `.ico`, is kept beside this crate
//! (`assets/tray-32.png`). A golden holds every one to the Python drawing, pixel for pixel.

use image::{ImageFormat, RgbaImage};

/// The app's icon file, every frame.
pub const ICO: &[u8] = include_bytes!("../../../../assets/icons/bounty-board.ico");
/// The tray icon at the size Windows loads for the tray before scaling it to the taskbar's.
pub const TRAY_PNG: &[u8] = include_bytes!("../assets/tray-32.png");
/// The 96 px drawing of the window icon.
pub const ICON_96_PNG: &[u8] = include_bytes!("../assets/icon-96.png");
/// The size of [`ICON_96_PNG`].
pub const EXTRA: u32 = 96;
/// At this size and below the icon is the simplified design.
pub const SMALL: u32 = 24;
/// The tray icon's size.
pub const TRAY: u32 = 32;

/// One frame of an `.ico`: its size, its directory entry and where its image is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    pub size: u32,
    /// The directory entry's first 12 bytes (size, colours, planes, bits, length).
    entry: [u8; 12],
    offset: usize,
    length: usize,
}

/// The frames an `.ico` holds, from its directory; `None` when it isn't one.
pub fn frames(ico: &[u8]) -> Option<Vec<Frame>> {
    let word = |at: usize| {
        ico.get(at..at + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
    };
    let long = |at: usize| {
        ico.get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    if word(0)? != 0 || word(2)? != 1 {
        return None;
    }
    (0..usize::from(word(4)?))
        .map(|index| {
            let at = 6 + 16 * index;
            let entry: [u8; 12] = ico.get(at..at + 12)?.try_into().ok()?;
            let (length, offset) = (long(at + 8)? as usize, long(at + 12)? as usize);
            ico.get(offset..offset.checked_add(length)?)?;
            let size = if entry[0] == 0 {
                256
            } else {
                u32::from(entry[0])
            };
            Some(Frame {
                size,
                entry,
                offset,
                length,
            })
        })
        .collect()
}

/// `frame` of `ico` as an image: wrapped as a one-frame `.ico`, which reads both PNG and bitmap frames.
pub fn decode(ico: &[u8], frame: &Frame) -> image::ImageResult<RgbaImage> {
    /// The one-frame file's header and directory entry, before the image.
    const HEAD: u32 = 6 + 16;
    let mut single = vec![0, 0, 1, 0, 1, 0];
    single.extend_from_slice(&frame.entry);
    single.extend_from_slice(&HEAD.to_le_bytes());
    single.extend_from_slice(&ico[frame.offset..frame.offset + frame.length]);
    Ok(image::load_from_memory_with_format(&single, ImageFormat::Ico)?.into_rgba8())
}

/// The frames of the app's icon, which its tests prove to be a readable `.ico`.
fn app_frames() -> Vec<Frame> {
    frames(ICO).expect("the compiled-in app icon is an .ico (its tests read every frame)")
}

/// The window icon at `size` px, the Python app's drawing (`draw_icon(size)`): a frame of the `.ico` or the 96 px
/// drawing; `None` for any other size.
pub fn icon(size: u32) -> Option<RgbaImage> {
    if size == EXTRA {
        return Some(png(ICON_96_PNG));
    }
    let frame = app_frames().into_iter().find(|frame| frame.size == size)?;
    Some(
        decode(ICO, &frame)
            .expect("every frame of the compiled-in app icon reads (its tests read them)"),
    )
}

/// The notification-area icon at `size` px, always the simplified design (`draw_tray_icon(size)`): the `.ico`'s
/// frame up to [`SMALL`], the drawing at [`TRAY`]; `None` for any other size.
pub fn tray_icon(size: u32) -> Option<RgbaImage> {
    match size {
        TRAY => Some(tray()),
        size if size <= SMALL => icon(size),
        _ => None,
    }
}

/// The notification-area icon at the size Windows loads for the tray ([`TRAY`]).
pub fn tray() -> RgbaImage {
    png(TRAY_PNG)
}

/// One of the compiled-in PNG drawings.
fn png(bytes: &[u8]) -> RgbaImage {
    image::load_from_memory_with_format(bytes, ImageFormat::Png)
        .expect("the compiled-in icon drawings are PNGs (their tests read them)")
        .into_rgba8()
}
