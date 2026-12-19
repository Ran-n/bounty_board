/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 18:55:18.638027
+ Revised: 	2026/12/15 19:03:12.497273
*/

//! A PNG judged as PIL judges it on opening and in `verify`: chunk by chunk, each one's name and checksum
//! checked, its pixels never decoded (a PNG whose pixel data is garbled under a correct checksum passes).
//!
//! Opening reads the chunks before the first `IDAT`: one cut short, misnamed or with a wrong checksum there and
//! PIL can't identify the file, except data cut short, which is an `OSError`. `verify` then reads every chunk
//! from that `IDAT` to `IEND`: a header cut short or data cut short is an `OSError`, a misnamed chunk or a
//! checksum cut short or wrong a `SyntaxError`.

/// A PNG file's first 8 bytes.
const SIGNATURE: usize = 8;
/// A chunk's length and name.
const HEADER: usize = 8;
/// A chunk's checksum.
const CHECKSUM: usize = 4;

/// What is wrong with a chunk, as PIL's `ChunkStream` finds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    /// Fewer than 4 bytes left for its length (`struct.error`).
    ShortHeader,
    /// Its name isn't four letters, digits or underscores, or is cut short.
    BadName,
    /// Its data is cut short ("Truncated File Read").
    ShortData,
    /// Its checksum is cut short or doesn't match.
    BadChecksum,
    /// `IEND` comes before any `IDAT`: PIL's `verify` fails looking for the pixels with an `IndexError`, which
    /// the Python app let through as an unexpected failure (docs/design-decisions.md, 2026-12-15).
    NoPixels,
}

/// One chunk: its name, and where the next one starts.
struct Chunk<'a> {
    name: &'a [u8],
    next: usize,
}

/// The chunk at `at`, its data and checksum read only when `whole` (not for the `IDAT` opening stops at).
fn chunk(content: &[u8], at: usize, whole: Whole) -> Result<Chunk<'_>, Fault> {
    let rest = content.get(at..).unwrap_or_default();
    if rest.len() < 4 {
        return Err(Fault::ShortHeader);
    }
    let name = rest.get(4..HEADER).ok_or(Fault::BadName)?;
    if !name.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_') {
        return Err(Fault::BadName);
    }
    if whole == Whole::No {
        return Ok(Chunk { name, next: at });
    }
    let length = u32::from_be_bytes([rest[0], rest[1], rest[2], rest[3]]);
    let end = usize::try_from(length).map_or(usize::MAX, |length| length.saturating_add(HEADER));
    let data = rest.get(HEADER..end).ok_or(Fault::ShortData)?;
    let checksum = rest.get(end..end + CHECKSUM).ok_or(Fault::BadChecksum)?;
    if crc32(&[name, data]).to_be_bytes() != checksum {
        return Err(Fault::BadChecksum);
    }
    Ok(Chunk {
        name,
        next: at + end + CHECKSUM,
    })
}

/// Whether a chunk is read whole or only its header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Whole {
    Yes,
    No,
}

/// Opening: the chunks before the first `IDAT` (or `IEND`) read and checked; where that chunk starts.
pub(crate) fn open(content: &[u8]) -> Result<usize, Fault> {
    let mut at = SIGNATURE;
    loop {
        let header = chunk(content, at, Whole::No)?;
        if matches!(header.name, b"IDAT" | b"IEND") {
            return Ok(at);
        }
        at = chunk(content, at, Whole::Yes)?.next;
    }
}

/// `verify`: every chunk from `at` (the first `IDAT`, or `IEND` when there is none) to `IEND` read and checked;
/// `IEND`'s checksum isn't.
pub(crate) fn verify(content: &[u8], mut at: usize) -> Result<(), Fault> {
    if chunk(content, at, Whole::No)?.name == b"IEND" {
        return Err(Fault::NoPixels);
    }
    loop {
        if chunk(content, at, Whole::No)?.name == b"IEND" {
            return Ok(());
        }
        at = chunk(content, at, Whole::Yes)?.next;
    }
}

/// The PIL error a fault on opening stands for: all but data cut short leave the file unidentified.
pub(crate) fn opening_kind(fault: Fault) -> &'static str {
    match fault {
        Fault::ShortData => "OSError",
        Fault::ShortHeader | Fault::BadName | Fault::BadChecksum => "UnidentifiedImageError",
        Fault::NoPixels => "IndexError",
    }
}

/// The PIL error a fault in `verify` stands for.
pub(crate) fn verify_kind(fault: Fault) -> &'static str {
    match fault {
        Fault::ShortHeader | Fault::ShortData => "OSError",
        Fault::BadName | Fault::BadChecksum => "SyntaxError",
        Fault::NoPixels => "IndexError",
    }
}

/// The CRC-32 (ISO-HDLC, as zlib's `crc32`) of `parts` one after the other.
pub(crate) fn crc32(parts: &[&[u8]]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in parts.iter().flat_map(|part| part.iter()) {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}
