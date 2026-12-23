/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:22.194782
+ Revised: 	2026/12/15 20:24:22.194782
*/

//! Why a typed value can't be saved in a player field. The shapes are Python's regular expressions read by hand,
//! with Python's whitespace (`\s`, `str.strip`) and decimal digits (`\d`), so a value passes here exactly when it
//! passed in the Python app.

use bounty_board_core::text;
use bounty_board_events::phone_countries::{country_named, phone_country};
use bounty_board_i18n::Translator;
use jiff::civil::Date;

/// Why `value` can't be saved in field `name`, in the language in use; `None` when it can (empty is always
/// fine).
pub fn field_error(name: &str, value: &str, today: Date) -> Option<String> {
    field_error_in(bounty_board_i18n::shared(), name, value, today)
}

/// [`field_error`] in `translator`'s language.
pub fn field_error_in(
    translator: &Translator,
    name: &str,
    value: &str,
    today: Date,
) -> Option<String> {
    let value = text::strip(value);
    if value.is_empty() {
        return None;
    }
    let key = error_key(name, value, today)?;
    Some(translator.t(key, &[]))
}

/// The `player.error.*` key of what is wrong with a stripped, non-empty `value`.
fn error_key(name: &str, value: &str, today: Date) -> Option<&'static str> {
    let wrong = match name {
        "email" | "alert_email" => !is_email(value),
        "telegram_chat_id" => !is_chat_id(value),
        "phone_country" => phone_country(value).is_none(),
        "country" => country_named(value).is_none(),
        "phone" => !is_phone(value),
        "bandai_id" => !value.chars().all(|c| c.is_ascii_digit()),
        "birth_date" => return birth_date_error(value, today),
        _ => false,
    };
    let key = match name {
        "email" | "alert_email" => "player.error.email",
        "telegram_chat_id" => "player.error.telegram_chat_id",
        "phone_country" => "player.error.phone_country",
        "country" => "player.error.country",
        "phone" => "player.error.phone",
        _ => "player.error.bandai_id",
    };
    wrong.then_some(key)
}

fn birth_date_error(value: &str, today: Date) -> Option<&'static str> {
    match birth_date(value) {
        None => Some("player.error.birth_date"),
        Some(born) if born > today => Some("player.error.future"),
        Some(_) => None,
    }
}

/// `[^@\s]+@[^@\s]+\.[^@\s]+`, the whole value: one `@`, no whitespace, a dot inside the part after it.
fn is_email(value: &str) -> bool {
    if value.chars().any(text::is_space) {
        return false;
    }
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    let dotted = domain
        .char_indices()
        .any(|(at, c)| c == '.' && at > 0 && at + 1 < domain.len());
    !local.is_empty() && !domain.contains('@') && dotted
}

/// `\+?[\d ()./-]{6,20}`, the whole value: an optional plus, then 6 to 20 digits (of any script), spaces,
/// brackets, dots, slashes and dashes.
fn is_phone(value: &str) -> bool {
    let rest = value.strip_prefix('+').unwrap_or(value);
    let allowed = |c: char| text::decimal_value(c).is_some() || " ()./-".contains(c);
    (6..=20).contains(&rest.chars().count()) && rest.chars().all(allowed)
}

/// A Telegram chat ID, `-?\d{1,20}` in ASCII digits: a person's is positive, a group's negative.
fn is_chat_id(value: &str) -> bool {
    let digits = value.strip_prefix('-').unwrap_or(value);
    (1..=20).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())
}

/// The date of a value shaped exactly `YYYY-MM-DD` in ASCII digits; `None` for any other shape or a day that
/// doesn't exist.
fn birth_date(value: &str) -> Option<Date> {
    let bytes = value.as_bytes();
    let shaped = bytes.len() == 10
        && bytes.iter().enumerate().all(|(at, b)| match at {
            4 | 7 => *b == b'-',
            _ => b.is_ascii_digit(),
        });
    if !shaped {
        return None;
    }
    let number = |range: std::ops::Range<usize>| value[range].parse::<i16>().ok();
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    if year < 1 {
        return None; // Python's dates start at year 1
    }
    Date::new(year, i8::try_from(month).ok()?, i8::try_from(day).ok()?).ok()
}
