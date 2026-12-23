/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:22.466224
+ Revised: 	2026/12/23 15:00:23.433000
*/

//! One picture downloaded: the whole download within a deadline (each read has its own timeout too, but a server
//! trickling a byte at a time would hold it on), refused while downloading once over the size cap, and checked to
//! be a picture (an HTML challenge page answers 200 too).

use crate::png_chunks;
use bounty_board_core::pictures::PictureError;
use bounty_board_http::{Client, Request, Stream, Timeouts, USER_AGENT, status_line};
use image::{ImageError, ImageFormat, ImageReader};
use std::io::{Cursor, Read};
use std::time::{Duration, Instant};

/// How long each step of a download may take.
pub const TIMEOUT: Duration = Duration::from_secs(20);
/// Longest a whole download may take.
pub const DEADLINE: Duration = Duration::from_secs(120);
/// A picture bigger than this is refused while downloading, not held in memory first.
pub const MAX_PICTURE_BYTES: usize = 20 * 1024 * 1024;
/// Pictures with more pixels than twice this are refused as decompression bombs (PIL's `MAX_IMAGE_PIXELS`).
pub const MAX_IMAGE_PIXELS: u64 = 89_478_485;

const CHUNK: usize = 64 * 1024;

/// The limits of one download.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Each step (connecting, each read).
    pub timeout: Duration,
    /// The whole download.
    pub deadline: Duration,
    /// The picture's size.
    pub max_bytes: usize,
    /// Half the pixels a picture may have (PIL refuses twice its `MAX_IMAGE_PIXELS`).
    pub max_pixels: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            timeout: TIMEOUT,
            deadline: DEADLINE,
            max_bytes: MAX_PICTURE_BYTES,
            max_pixels: MAX_IMAGE_PIXELS,
        }
    }
}

/// The picture at `url`; a [`PictureError`] (saying why, without the address) when it can't be had, is over
/// the size cap or isn't a picture. Asked once, as the Python app's plain `client.stream`: a passing failure fails
/// it, and the next lookup tries again.
pub fn fetch_picture(client: &Client, url: &str, limits: &Limits) -> Result<Vec<u8>, PictureError> {
    let request = Request::get(url)
        .header("user-agent", USER_AGENT)
        .timeouts(Timeouts::all(limits.timeout))
        .limit(u64::MAX)
        .follow_redirects()
        .once();
    let deadline = Instant::now() + limits.deadline;
    let answer = client
        .open(&request)
        .map_err(|error| PictureError(error.reason().to_string()))?;
    // any final answer outside 2xx fails, as httpx's `raise_for_status` (a 304, a 3xx with no Location)
    if !(200..300).contains(&answer.status()) {
        return Err(PictureError(status_line(answer.status())));
    }
    let content = read_body(answer, deadline, limits)?;
    check_picture(&content, limits.max_pixels)?;
    Ok(content)
}

/// The body, chunk by chunk, until the deadline or the size cap.
fn read_body(answer: Stream, deadline: Instant, limits: &Limits) -> Result<Vec<u8>, PictureError> {
    let mut reader = answer.reader();
    let (mut content, mut chunk) = (Vec::new(), vec![0; CHUNK]);
    loop {
        let read = reader
            .read(&mut chunk)
            .map_err(|error| PictureError(error.to_string()))?;
        if read == 0 {
            return Ok(content);
        }
        if Instant::now() > deadline {
            let seconds = limits.deadline.as_secs_f64();
            return Err(PictureError(format!("took longer than {seconds} s")));
        }
        if content.len() + read > limits.max_bytes {
            let megabytes = limits.max_bytes / 1024 / 1024;
            return Err(PictureError(format!("bigger than {megabytes} MB")));
        }
        content.extend_from_slice(&chunk[..read]);
    }
}

/// Fails unless `content` is a picture PIL opens and verifies, of at most twice `max_pixels` pixels.
fn check_picture(content: &[u8], max_pixels: u64) -> Result<(), PictureError> {
    picture_problem(content, max_pixels)
        .map_err(|kind| PictureError(format!("not a readable picture ({kind})")))
}

/// What is wrong with `content` as a picture, named as PIL named it. PIL opens a picture by reading its header
/// (a PNG's chunks up to its pixels, a WebP's whole container, an icon's PNGs) and its `verify` only reads a
/// PNG's other chunks: pixels cut short or garbled past the header pass, as they did in the Python app.
fn picture_problem(content: &[u8], max_pixels: u64) -> Result<(), &'static str> {
    let format = image::guess_format(content).map_err(|_| "UnidentifiedImageError")?;
    match format {
        ImageFormat::Png => png_problem(content, max_pixels),
        ImageFormat::Ico => icon_problem(content, max_pixels),
        // libwebp's demuxer, which PIL opens a WebP with, refuses a container cut short
        ImageFormat::WebP if !webp_complete(content) => Err("OSError"),
        _ => size_problem(content, format, max_pixels, header_kind(format)),
    }
}

fn reader(content: &[u8], format: ImageFormat) -> ImageReader<Cursor<&[u8]>> {
    ImageReader::with_format(Cursor::new(content), format)
}

/// The header read and the size within PIL's bomb limit, as PIL's opening checks them.
fn size_problem(
    content: &[u8],
    format: ImageFormat,
    max_pixels: u64,
    kind: impl Fn(ImageError) -> &'static str,
) -> Result<(), &'static str> {
    let (width, height) = reader(content, format).into_dimensions().map_err(kind)?;
    if u64::from(width) * u64::from(height) > max_pixels.saturating_mul(2) {
        return Err("DecompressionBombError");
    }
    Ok(())
}

/// A PNG: its chunks before the pixels on opening, its size, then the rest of its chunks in `verify`.
fn png_problem(content: &[u8], max_pixels: u64) -> Result<(), &'static str> {
    let at = png_chunks::open(content).map_err(png_chunks::opening_kind)?;
    let verified = png_chunks::verify(content, at);
    // with no pixels there is no size to read: PIL's `verify` fails on it, and nothing before it does
    if verified == Err(png_chunks::Fault::NoPixels) {
        return Err(png_chunks::verify_kind(png_chunks::Fault::NoPixels));
    }
    size_problem(
        content,
        ImageFormat::Png,
        max_pixels,
        header_kind(ImageFormat::Png),
    )?;
    verified.map_err(png_chunks::verify_kind)
}

/// An icon: PIL opens its PNGs whole; past its opening, a broken icon is an `OSError` whatever the decoder calls
/// it.
fn icon_problem(content: &[u8], max_pixels: u64) -> Result<(), &'static str> {
    let pngs = icon_pngs(content)?;
    size_problem(content, ImageFormat::Ico, max_pixels, |_| "OSError")?;
    match reader(content, ImageFormat::Ico).decode() {
        // the decoder takes only RGBA PNGs inside an icon; PIL takes them all, and each was decoded already
        Err(_) if pngs == Pngs::All => Ok(()),
        decoded => decoded.map(drop).map_err(|_| "OSError"),
    }
}

/// Whether a WebP's RIFF container is whole: every chunk inside the size it declares, and that size inside the
/// file (libwebp's demuxer, which PIL opens a WebP with, takes nothing less).
pub(crate) fn webp_complete(content: &[u8]) -> bool {
    let declared = content
        .get(4..8)
        .map(|size| u32::from_le_bytes([size[0], size[1], size[2], size[3]]));
    let end = declared
        .and_then(|size| usize::try_from(size).ok()?.checked_add(8))
        .unwrap_or_default();
    let mut at = 12;
    while at < end {
        let Some(size) = content.get(at + 4..at + 8) else {
            return false;
        };
        let size = u32::from_le_bytes([size[0], size[1], size[2], size[3]]);
        let padded = usize::try_from(size).map_or(usize::MAX, |size| size.saturating_add(size & 1));
        at = at.saturating_add(8).saturating_add(padded);
    }
    at == end && end <= content.len()
}

/// The PIL error a `format` header that can't be read stands for: PIL's JPEG and WebP openers fail with an
/// `OSError`, the others with a `SyntaxError`, which leaves the file unidentified.
fn header_kind(format: ImageFormat) -> impl Fn(ImageError) -> &'static str {
    move |error| match (format, kind_of(&error)) {
        (ImageFormat::Jpeg | ImageFormat::WebP, kind) | (_, kind @ "DecompressionBombError") => {
            kind
        }
        _ => "UnidentifiedImageError",
    }
}

/// Whether every picture inside an icon is a PNG.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pngs {
    All,
    NotAll,
}

/// An icon as PIL opens it: its directory read, and each PNG inside it decoded on its own (a broken one, or an
/// entry pointing past the end, and PIL can't open the file).
fn icon_pngs(content: &[u8]) -> Result<Pngs, &'static str> {
    let unopened = "UnidentifiedImageError";
    let mut all = Pngs::All;
    for picture in icon_entries(content).ok_or(unopened)? {
        if !picture.starts_with(b"\x89PNG\r\n\x1a\n") {
            all = Pngs::NotAll;
            continue;
        }
        ImageReader::with_format(Cursor::new(picture), ImageFormat::Png)
            .decode()
            .map_err(|_| unopened)?;
    }
    Ok(all)
}

/// The most pictures an icon may hold (a real one has a few sizes): each is decoded, and a small file could name the
/// same one 65,535 times.
const ICON_PICTURES: u16 = 64;

/// The pictures an icon's directory points at; `None` when one points outside the file, or there are too many.
pub(crate) fn icon_entries(content: &[u8]) -> Option<Vec<&[u8]>> {
    let count = u16::from_le_bytes(content.get(4..6)?.try_into().ok()?);
    if count > ICON_PICTURES {
        return None;
    }
    (0..usize::from(count))
        .map(|index| {
            let entry = content.get(6 + 16 * index..22 + 16 * index)?;
            let size = u32::from_le_bytes(entry[8..12].try_into().ok()?);
            let offset = u32::from_le_bytes(entry[12..16].try_into().ok()?);
            let start = usize::try_from(offset).ok()?;
            content.get(start..start.checked_add(usize::try_from(size).ok()?)?)
        })
        .collect()
}

/// The PIL error a decoding failure stands for.
pub(crate) fn kind_of(error: &ImageError) -> &'static str {
    match error {
        ImageError::Unsupported(_) => "UnidentifiedImageError",
        ImageError::Limits(_) => "DecompressionBombError",
        _ => "OSError",
    }
}
