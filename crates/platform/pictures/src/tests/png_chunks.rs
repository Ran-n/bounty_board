/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 18:55:18.695832
+ Revised: 	2026/12/15 19:03:12.559467
*/

//! A PNG judged chunk by chunk, as PIL's opening and `verify` read it.

use super::files::png;
use crate::png_chunks::{Fault, crc32, open, opening_kind, verify, verify_kind};

/// Where the first `IDAT` starts in [`png`]: after the signature and the 25 bytes of `IHDR`.
const IDAT: usize = 33;

#[test]
fn unit_the_checksum_is_zlibs_crc32() {
    assert_eq!(crc32(&[b"123456789"]), 0xCBF4_3926);
    assert_eq!(crc32(&[b"1234", b"56789"]), 0xCBF4_3926);
    assert_eq!(crc32(&[]), 0);
}

#[test]
fn unit_opening_stops_at_the_pixels_and_verify_reads_on_to_the_end() {
    let content = png();
    assert_eq!(open(&content), Ok(IDAT));
    assert_eq!(verify(&content, IDAT), Ok(()));
}

#[test]
fn unit_a_wrong_checksum_before_the_pixels_leaves_the_file_unidentified() {
    let mut content = png();
    content[IDAT - 1] ^= 1;
    assert_eq!(open(&content), Err(Fault::BadChecksum));
    assert_eq!(open(&content[..IDAT - 2]), Err(Fault::BadChecksum));
    assert_eq!(opening_kind(Fault::BadChecksum), "UnidentifiedImageError");
    assert_eq!(opening_kind(Fault::ShortData), "OSError");
}

#[test]
fn unit_a_chunk_cut_short_or_misnamed_is_judged_as_pil_judges_it() {
    let content = png();
    assert_eq!(open(&content[..10]), Err(Fault::ShortHeader));
    assert_eq!(open(&content[..14]), Err(Fault::BadName));
    assert_eq!(open(&content[..20]), Err(Fault::ShortData));
    let mut misnamed = content.clone();
    misnamed[IDAT + 4] = b'!';
    assert_eq!(verify(&misnamed, IDAT), Err(Fault::BadName));
    let end = content.len() - 12; // without IEND
    assert_eq!(verify(&content[..end], IDAT), Err(Fault::ShortHeader));
    assert_eq!(verify(&content[..end + 5], IDAT), Err(Fault::BadName));
    assert_eq!(verify_kind(Fault::ShortHeader), "OSError");
    assert_eq!(verify_kind(Fault::BadName), "SyntaxError");
}

#[test]
fn unit_a_file_ending_before_its_pixels_opens_and_fails_verify() {
    let content = png();
    let end = content.len() - 12;
    let iend_first = [&content[..IDAT], &content[end..]].concat();
    assert_eq!(open(&iend_first), Ok(IDAT));
    assert_eq!(verify(&iend_first, IDAT), Err(Fault::NoPixels));
    assert_eq!(verify_kind(Fault::NoPixels), "IndexError");
    assert_eq!(opening_kind(Fault::NoPixels), "IndexError");
}
