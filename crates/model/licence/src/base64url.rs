/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:41.451504
+ Revised: 	2026/12/15 15:10:41.451504
*/

//! Unpadded base64url, as every binary value of the Clavren protocol is written, read exactly as the Python app
//! reads it (`base64.urlsafe_b64decode`, which is lenient): a character outside the alphabet is skipped, `+` and
//! `/` count as `-` and `_`, the bits left over after the last whole byte are dropped, and the first padding
//! that completes a group ends the text. Only `=` anywhere, a length one past a multiple of 4, or a text that
//! isn't ASCII is refused outright.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

/// Unpadded base64url of `data`.
pub fn b64encode(data: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(data)
}

/// The bytes of unpadded base64url `text`; `None` when it isn't (padding included).
pub fn b64decode(text: &str) -> Option<Vec<u8>> {
    let length = text.chars().count();
    if text.contains('=') || length % 4 == 1 || !text.is_ascii() {
        return None;
    }
    let padding = (4 - length % 4) % 4;
    let padded: Vec<u8> = text
        .bytes()
        .chain(std::iter::repeat_n(b'=', padding))
        .collect();
    a2b_base64(&padded)
}

/// The value of one base64 character (`-` and `+` both 62, `_` and `/` both 63).
fn sextet(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'-' | b'+' => Some(62),
        b'_' | b'/' => Some(63),
        _ => None,
    }
}

/// CPython's `binascii.a2b_base64` in its default, non-strict mode.
fn a2b_base64(ascii: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(ascii.len() / 4 * 3);
    let (mut position, mut left, mut pads) = (0_u8, 0_u8, 0_u8);
    for &byte in ascii {
        if byte == b'=' {
            pads += 1;
            if position >= 2 && position + pads >= 4 {
                return Some(out);
            }
            continue;
        }
        let Some(value) = sextet(byte) else {
            continue;
        };
        pads = 0;
        (position, left) = step(position, left, value, &mut out);
    }
    (position == 0).then_some(out)
}

/// One character into the group under way: the next position and the bits carried over.
fn step(position: u8, left: u8, value: u8, out: &mut Vec<u8>) -> (u8, u8) {
    match position {
        0 => (1, value),
        1 => {
            out.push((left << 2) | (value >> 4));
            (2, value & 0x0f)
        }
        2 => {
            out.push((left << 4) | (value >> 2));
            (3, value & 0x03)
        }
        _ => {
            out.push((left << 6) | value);
            (0, 0)
        }
    }
}
