/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:18.074247
+ Revised: 	2026/12/15 15:20:18.074247
*/

//! The saved pages of the official site (`tests/fixtures/*.html` of the Python app), which travel in the site's
//! golden, read once.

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

/// While the Python app is on the branch, the pages in the golden are still its fixtures.
#[test]
fn unit_the_saved_pages_are_the_python_fixtures() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures");
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return; // the Python app is gone (1.0): the golden is the copy
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".html"))
        .collect();
    names.sort();
    assert_eq!(names.len(), 13);
    for name in names {
        let saved = std::fs::read_to_string(folder.join(&name))
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(fixture_html(&name), saved.replace("\r\n", "\n"), "{name}");
    }
}
