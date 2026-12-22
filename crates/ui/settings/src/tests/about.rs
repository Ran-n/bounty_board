/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:37.552980
+ Revised: 	2026/12/22 11:00:21.590577
*/

//! The About section: its version, its licence and its pictures are the app's own.

use crate::sections::about::{LICENCE, LINKS, REPOSITORY, built};
use std::path::Path;

/// A file of the repository.
fn repository(path: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join(path)
}

fn text(path: &str) -> String {
    let path = repository(path);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

#[test]
fn unit_the_version_says_which_build_it_is() {
    bounty_board_i18n::choose("en");
    let said = built("1.2.3");
    assert!(said.starts_with("Version 1.2.3 · "), "{said}");
    assert!(
        said.ends_with("built from source") || said.contains("release for"),
        "{said}"
    );
}

#[test]
fn unit_the_licence_is_the_one_in_the_licence_file() {
    let file = text("LICENSE").to_lowercase();
    let words = LICENCE.to_lowercase();
    for word in words.split(' ').map(|word| word.trim_matches(['(', ')'])) {
        let word = word.trim_start_matches('v');
        assert!(file.contains(word), "{word:?} is not in LICENSE");
    }
}

#[test]
fn unit_the_links_open_pages_of_the_repository() {
    assert!(REPOSITORY.starts_with("https://github.com/"));
    for (id, key, page) in LINKS {
        assert!(id.starts_with("about-"), "{id}");
        assert_ne!(bounty_board_i18n::t(key), key, "{id}");
        if let Some(file) = page.strip_prefix("/blob/main/") {
            assert!(repository(file).exists(), "{file}");
        }
    }
}

#[test]
fn unit_the_icon_is_the_apps() {
    let shown: &[u8] = include_bytes!("../../assets/icon-96.png");
    let app = std::fs::read(repository("crates/platform/windows/assets/icon-96.png"));
    assert_eq!(shown, app.expect("the app's icon"));
}

/// The lines of a logo that draw something.
fn shapes(svg: &str) -> Vec<&str> {
    let start = svg.find("<path").expect("a path");
    let lines = svg[start..].lines().map(str::trim);
    lines.filter(|line| !line.starts_with("<!--")).collect()
}

/// gpui reads no media query: the dark logo is the same drawing in the original's own colours for a dark page.
#[test]
fn unit_the_dark_logo_is_the_original_in_its_dark_colours() {
    let original = include_str!("../../assets/breren-logo.svg");
    let dark = include_str!("../../assets/breren-logo-dark.svg");
    assert_eq!(shapes(original), shapes(dark));
    let (_, for_dark) = original
        .split_once("@media (prefers-color-scheme: dark)")
        .expect("its dark colours");
    let colors: Vec<&str> = for_dark.split('#').skip(1).map(|rest| &rest[..6]).collect();
    assert_eq!(colors.len(), 4);
    for color in colors {
        assert!(dark.contains(color), "{color}");
    }
}

/// gpui reads no media query: the light logo is the same drawing in the original's colours for a light page.
#[test]
fn unit_the_light_logo_is_the_original_in_its_light_colours() {
    let original = include_str!("../../assets/breren-logo.svg");
    let light = include_str!("../../assets/breren-logo-light.svg");
    assert_eq!(shapes(original), shapes(light));
    let (for_light, _) = original
        .split_once("@media (prefers-color-scheme: dark)")
        .expect("its dark colours after its light ones");
    let colors: Vec<&str> = for_light
        .split('#')
        .skip(1)
        .map(|rest| &rest[..6])
        .collect();
    assert_eq!(colors.len(), 4);
    for color in colors {
        assert!(light.contains(color), "{color}");
    }
}

/// gpui's SVG reader logs a warning of every media query it meets ("The @media rule is not supported"), which went to
/// the error log: drawn on a light page, the original logo put one there each time the app read it.
#[test]
fn regression_neither_logo_the_app_draws_holds_a_media_query() {
    let drawn = [
        include_str!("../../assets/breren-logo-light.svg"),
        include_str!("../../assets/breren-logo-dark.svg"),
    ];
    for logo in drawn {
        assert!(!logo.contains("@media"), "{logo}");
    }
}
