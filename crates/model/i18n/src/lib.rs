/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.088291
+ Revised: 	2026/12/23 04:18:08.184682
*/

//! Translations shared by every layer: the window, the alerts the model writes and the labels it builds. It
//! depends on nothing of the app's, so any crate may use it.
//!
//! The catalogs are the JSON files in `locales/` (one per language, English the source), the same bytes the 0.x
//! Python app shipped. Nested objects become dotted keys; a leaf object with `one` and `other` is a plural. A key
//! missing from a language falls back to English; a key missing from English is logged and shown as the key.
//!
//! The language is process-wide, as in the Python app: [`choose`] with [`SYSTEM`] follows the system language
//! given to [`configure`], any other value picks that language, and an unknown one falls back to English. The
//! free functions use one shared [`Translator`]; tests build their own so they can run side by side.

mod catalog;
mod dates;
mod fill;
pub use fill::placeholders;
mod translator;

#[cfg(test)]
mod tests;

pub use dates::{Moment, NeedsTimeOfDay};
pub use translator::{Translator, resolve};

use std::sync::LazyLock;

/// The language the catalogs are written in first, and every fallback.
pub const DEFAULT: &str = "en";

/// The `Settings.language` value that follows the system language.
pub const SYSTEM: &str = "";

/// Supported languages by code, each named in itself (how a language picker lists them), in picker order.
pub const LANGUAGES: [(&str, &str); 7] = [
    ("en", "English"),
    ("es", "Español"),
    ("gl", "Galego"),
    ("fr", "Français"),
    ("de", "Deutsch"),
    ("it", "Italiano"),
    ("ja", "日本語"),
];

/// The flag a language picker shows for each language: ISO 3166 country (or subdivision) code.
pub const FLAGS: [(&str, &str); 7] = [
    ("en", "gb"),
    ("es", "es"),
    ("gl", "es-ga"),
    ("fr", "fr"),
    ("de", "de"),
    ("it", "it"),
    ("ja", "jp"),
];

/// One value a text's `{name}` placeholder is filled with.
pub type Value<'a> = (&'a str, &'a dyn std::fmt::Display);

static SHARED: LazyLock<Translator> = LazyLock::new(Translator::bundled);

/// The translator the whole app shares.
pub fn shared() -> &'static Translator {
    &SHARED
}

/// Remember the system's locale tag; returns the language it resolves to.
pub fn configure(system_tag: Option<&str>) -> &'static str {
    SHARED.configure(system_tag)
}

/// The language the system's locale resolved to.
pub fn system_language() -> &'static str {
    SHARED.system_language()
}

/// Use the language a `Settings.language` value names ([`SYSTEM`] = the system's); returns it.
pub fn choose(setting: &str) -> &'static str {
    SHARED.choose(setting)
}

/// The language in use.
pub fn language() -> &'static str {
    SHARED.language()
}

/// The text for `key` in the language in use.
pub fn t(key: &str) -> String {
    SHARED.t(key, &[])
}

/// The text for `key` in the language in use, with `{name}` placeholders filled from `values`.
pub fn t_with(key: &str, values: &[Value<'_>]) -> String {
    SHARED.t(key, values)
}

/// Plural text: the `one` or `other` form of `key` for `count`, which fills `{count}`.
pub fn tn(key: &str, count: i64, values: &[Value<'_>]) -> String {
    SHARED.tn(key, count, values)
}

/// Translated name of a known value (a region, a field) under `group`; `name` itself when unknown.
pub fn label(group: &str, name: &str) -> String {
    SHARED.label(group, name)
}

/// `moment` in the language's pattern for `style` (`date.<style>` in the catalog).
pub fn format_date(moment: impl Into<Moment>, style: &str) -> Result<String, NeedsTimeOfDay> {
    SHARED.format_date(moment.into(), style)
}

/// `value` with `digits` decimals and the language's decimal separator.
pub fn decimal(value: f64, digits: usize) -> String {
    SHARED.decimal(value, digits)
}
