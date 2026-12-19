/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:41.663202
+ Revised: 	2026/12/15 15:10:41.663202
*/

//! How a typed licence key is read: `BRN` and 16 symbols of Crockford's base 32.

/// What every Bounty Board key starts with.
pub const KEY_PREFIX: &str = "BRN";
/// How many symbols follow the prefix.
pub const KEY_BODY_LENGTH: usize = 16;
/// Crockford's base 32: no I, L, O or U, so a key read aloud or copied by hand can't be misread.
pub const CROCKFORD: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// The canonical form of a typed key (`BRN` and 16 symbols), or `None` when it can't be one.
///
/// Case, spaces, tabs and dashes don't matter; `I`/`L` read as `1` and `O` as `0`. Upper case is Unicode's (as
/// Python's `str.upper`): a dotless `ı` reads as `I`, so `1`; a letter whose upper case is two letters is refused.
pub fn normalize_key(typed: &str) -> Option<String> {
    let mut key = String::with_capacity(KEY_PREFIX.len() + KEY_BODY_LENGTH);
    for character in typed.chars().filter(|c| !matches!(c, ' ' | '-' | '\t')) {
        key.push(symbol(character)?);
    }
    let body = key.strip_prefix(KEY_PREFIX)?;
    (body.len() == KEY_BODY_LENGTH).then_some(key)
}

/// The Crockford symbol `character` stands for, if any.
fn symbol(character: char) -> Option<char> {
    let mut upper = character.to_uppercase();
    let first = upper.next()?;
    if upper.next().is_some() {
        return None;
    }
    let read = match first {
        'I' | 'L' => '1',
        'O' => '0',
        other => other,
    };
    CROCKFORD.contains(read).then_some(read)
}
