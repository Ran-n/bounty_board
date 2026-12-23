/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:23.215415
+ Revised: 	2026/12/15 15:20:23.215415
*/

//! The names pictures are kept under: the Python app's, so its saved copies are found again.

use crate::names::file_name;
use proptest::prelude::*;
use std::collections::BTreeMap;

const GOLDEN: &str = include_str!("../../goldens/names.json");

#[test]
fn golden_picture_names_match_the_python_app() {
    let names: BTreeMap<String, String> = serde_json::from_str(GOLDEN).unwrap_or_default();
    assert!(names.len() >= 16);
    for (url, name) in names {
        assert_eq!(file_name(&url), name, "{url:?}");
    }
}

#[test]
fn unit_the_address_is_read_as_python_splits_it() {
    let hash = |url: &str| blake3::hash(url.as_bytes()).to_hex().to_string();
    let cases = [
        ("  https://img.test/a.PNG", ".png"),
        ("https://img.test/a.p\tng", ".png"),
        ("1http://img.test/x/y.gif", ".gif"),
        ("ht~tp://img.test/y.gif", ".gif"),
        ("no-colon/z.jpg?x.webp", ".jpg"),
        ("//img.test", ".img"),
        ("//img.test?q.png", ".img"),
        ("https://img.test/a.gif/.", ".gif"),
        ("mailto:a.b", ".b"),
    ];
    for (url, extension) in cases {
        assert_eq!(
            file_name(url),
            format!("{}{extension}", hash(url)),
            "{url:?}"
        );
    }
}

proptest! {
    #[test]
    fn property_every_name_is_a_hash_and_a_short_plain_extension(url in "\\PC{0,40}") {
        let name = file_name(&url);
        let (hash, extension) = name.split_at(64);
        let expected = blake3::hash(url.as_bytes()).to_hex();
        prop_assert_eq!(hash, expected.as_str());
        prop_assert!(extension.starts_with('.') && (2..=6).contains(&extension.len()));
        prop_assert!(extension[1..].bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()));
    }
}
