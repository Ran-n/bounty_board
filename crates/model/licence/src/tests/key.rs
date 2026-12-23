/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:43.040972
+ Revised: 	2026/12/15 15:55:33.282929
*/

//! Ported from `tests/domain/test_licence.py`: how a typed key reads, pinned by Clavren's test vector key.

use crate::key::{CROCKFORD, KEY_PREFIX, normalize_key};
use proptest::prelude::*;

#[test]
fn test_every_way_of_typing_the_vector_key_reads_the_same() {
    for typed in [
        "BRN-79YN-44XQ-W025-377Z",
        "brn 79yn 44xq w025 377z",
        "BRN79YN44XQWO25377Z",
        " brn-79yn44xq-wO25-377z ",
    ] {
        assert_eq!(
            normalize_key(typed).as_deref(),
            Some("BRN79YN44XQW025377Z"),
            "{typed}"
        );
    }
}

#[test]
fn test_i_and_l_read_as_one() {
    let with_i = normalize_key("BRN-79YN-44XQ-W025-3I7Z");
    assert_eq!(with_i, normalize_key("BRN-79YN-44XQ-W025-3l7Z"));
    assert_eq!(with_i.as_deref(), Some("BRN79YN44XQW025317Z"));
}

#[test]
fn test_malformed_keys_are_refused() {
    for typed in [
        "",
        "BRN",
        "BRN-79YN-44XQ-W025-377",
        "BRN-79YN-44XQ-W025-377ZZ",
        "XYZ-79YN-44XQ-W025-377Z",
        "79YN-44XQ-W025-377Z-BRNA",
        "BRN-79YN-44XQ-W025-377U",
        "BRN-79YN-44XQ-W025-377!",
        "BRN-79YN-44XQ-W025-377\u{1e90}",
    ] {
        assert_eq!(normalize_key(typed), None, "{typed}");
    }
}

/// A canonical key the way it is printed: the prefix, then its body in dashed groups of four.
fn format_key(canonical: &str) -> String {
    let body: Vec<char> = canonical[KEY_PREFIX.len()..].chars().collect();
    let groups = body.chunks(4).map(|group| group.iter().collect::<String>());
    std::iter::once(KEY_PREFIX.to_owned())
        .chain(groups)
        .collect::<Vec<_>>()
        .join("-")
}

proptest! {
    #[test]
    fn property_any_key_formats_and_reads_back_however_it_is_typed(body in "[0-9ABCDEFGHJKMNPQRSTVWXYZ]{16}") {
        let canonical = format!("BRN{body}");
        let formatted = format_key(&canonical);
        prop_assert_eq!(normalize_key(&formatted), Some(canonical.clone()));
        let typed = formatted.to_lowercase().replace('-', " ");
        prop_assert_eq!(normalize_key(&typed), Some(canonical));
    }

    #[test]
    fn property_a_read_key_is_always_canonical(
        typed in proptest::collection::vec(any::<char>(), 0..=40).prop_map(String::from_iter)
    ) {
        if let Some(key) = normalize_key(&typed) {
            prop_assert!(key.starts_with("BRN") && key.chars().count() == 19);
            prop_assert!(key.chars().all(|c| CROCKFORD.contains(c)));
        }
    }

    #[test]
    fn property_a_read_key_is_always_canonical_near_keys(typed in "[0-9A-Za-z \\-\t\u{131}\u{df}!]{0,40}") {
        if let Some(key) = normalize_key(&format!("BRN{typed}")) {
            prop_assert!(key.starts_with("BRN") && key.len() == 19);
            prop_assert!(key.chars().all(|c| CROCKFORD.contains(c)));
        }
    }
}
