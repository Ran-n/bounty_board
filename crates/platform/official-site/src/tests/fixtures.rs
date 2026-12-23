/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:18.074247
+ Revised: 	2026/12/23 04:18:08.576222
*/

//! The saved pages of the official site (the 0.x Python app's `tests/fixtures/*.html`, on branch `python`), which
//! travel in the site's golden, read once.

use serde_json::Value;
use std::sync::LazyLock;

static SITE: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../goldens/site.json"))
        .unwrap_or_else(|error| panic!("a golden that isn't JSON: {error}"))
});

/// The site's golden: every saved page, the snippets and what Python parses from each.
pub(super) fn site() -> &'static Value {
    &SITE
}

/// One saved page, as Python's `fixture_html(name)` reads it.
pub(super) fn fixture_html(name: &str) -> &'static str {
    SITE["fixtures"][name]["html"]
        .as_str()
        .unwrap_or_else(|| panic!("no saved page {name}"))
}
