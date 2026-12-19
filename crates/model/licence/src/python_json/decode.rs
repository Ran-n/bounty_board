/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:55:22.179967
+ Revised: 	2026/12/15 15:55:22.179967
*/

//! Bytes as text, in the encoding `json.detect_encoding` finds (UTF-8, -16 or -32, a byte order mark or the
//! zero bytes telling which), as UTF-16 units with surrogates let through (`surrogatepass`).

/// `raw` as text in the encoding `json.detect_encoding` finds, as UTF-16 units (`surrogatepass`).
pub(super) fn decode(raw: &[u8]) -> Result<Vec<u16>, String> {
    match raw {
        [0, 0, 0xFE, 0xFF, rest @ ..] => utf32(rest, u32::from_be_bytes),
        [0xFF, 0xFE, 0, 0, rest @ ..] => utf32(rest, u32::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => utf8(rest),
        [0, second, _, _, ..] if *second != 0 => utf16(raw, u16::from_be_bytes),
        [0, 0, _, _, ..] => utf32(raw, u32::from_be_bytes),
        [_, 0, third, fourth, ..] if *third != 0 || *fourth != 0 => utf16(raw, u16::from_le_bytes),
        [_, 0, _, _, ..] => utf32(raw, u32::from_le_bytes),
        [0, _] => utf16(raw, u16::from_be_bytes),
        [_, 0] => utf16(raw, u16::from_le_bytes),
        _ => utf8(raw),
    }
}

fn utf16(raw: &[u8], unit: fn([u8; 2]) -> u16) -> Result<Vec<u16>, String> {
    let (pairs, rest) = raw.as_chunks::<2>();
    if !rest.is_empty() {
        return Err("truncated UTF-16".to_owned());
    }
    Ok(pairs.iter().map(|pair| unit(*pair)).collect())
}

fn utf32(raw: &[u8], unit: fn([u8; 4]) -> u32) -> Result<Vec<u16>, String> {
    let (quads, rest) = raw.as_chunks::<4>();
    if !rest.is_empty() {
        return Err("truncated UTF-32".to_owned());
    }
    let mut units = Vec::with_capacity(quads.len());
    for quad in quads {
        let point = unit(*quad);
        match point {
            0..=0xFFFF => units.push(u16::try_from(point).unwrap_or_default()),
            0x1_0000..=0x10_FFFF => {
                let mut pair = [0; 2];
                let character = char::from_u32(point).unwrap_or_default();
                units.extend_from_slice(character.encode_utf16(&mut pair));
            }
            _ => return Err(format!("{point:#x} is not a character")),
        }
    }
    Ok(units)
}

/// UTF-8 with surrogates let through (`surrogatepass`: `ED A0 80` is U+D800).
fn utf8(raw: &[u8]) -> Result<Vec<u16>, String> {
    let mut units = Vec::with_capacity(raw.len());
    let mut rest = raw;
    loop {
        match std::str::from_utf8(rest) {
            Ok(text) => {
                units.extend(text.encode_utf16());
                return Ok(units);
            }
            Err(error) => {
                let (valid, after) = rest.split_at(error.valid_up_to());
                units.extend(String::from_utf8_lossy(valid).encode_utf16());
                let [0xED, second @ 0xA0..=0xBF, third @ 0x80..=0xBF, ..] = *after else {
                    return Err(format!("not UTF-8: {error}"));
                };
                units.push(0xD000 | (u16::from(second & 0x3F) << 6) | u16::from(third & 0x3F));
                rest = &after[3..];
            }
        }
    }
}
