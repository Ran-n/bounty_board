/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:14.736667
+ Revised: 	2026/12/27 12:16:12.753218
*/

//! Rules the window keeps by construction, read from the source of every `ui` crate: the ported cases of
//! `tests/ui/test_accessibility_guards.py` and `test_background_work.py`. Each exception is named, so a new one is
//! a decision, not an accident.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// The ways out of the window, each behind one module of this crate, which a driven window answers itself.
const WAYS_OUT: [(&str, &str); 4] = [
    ("write_to_clipboard(", "clipboard.rs"),
    ("read_from_clipboard(", "clipboard.rs"),
    ("cx.open_url(", "links.rs"),
    ("prompt_for_", "pick.rs"),
];
/// Files that may take a click on an element of their own, and why: the keyboard has another way to the same.
const CLICKABLE: [(&str, &str); 2] = [
    (
        "popover.rs",
        "a row of an open list, which the arrow keys and Enter go through",
    ),
    ("messages.rs", "a message leaves by itself"),
];

const NONE: Vec<PathBuf> = Vec::new();

/// Every source file under `crates/ui` with its code, tests and comments left out.
fn sources() -> Vec<(PathBuf, String)> {
    let shared = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut folders = vec![shared.parent().expect("crates/ui").to_owned()];
    let mut found = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).expect("a folder of the repository") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                folders.extend(Some(path).filter(|path| !path.ends_with("tests")));
            } else if path.extension().is_some_and(|kind| kind == "rs")
                && !path.ends_with("tests.rs")
            {
                let code = code(&fs::read_to_string(&path).expect("a source file"));
                found.push((path, code));
            }
        }
    }
    assert!(found.len() > 30, "the sources are where they were");
    found
}

fn code(text: &str) -> String {
    let lines = text.lines();
    let code = lines.filter(|line| !line.trim_start().starts_with("//"));
    code.collect::<Vec<_>>().join("\n")
}

/// The files that hold one of `codes`, the `allowed` ones left out.
fn files_with(codes: &[&str], allowed: &[&str]) -> Vec<PathBuf> {
    let holds = |text: &str| codes.iter().any(|code| text.contains(code));
    let files = sources().into_iter().filter(|(_, text)| holds(text));
    files
        .map(|(path, _)| path)
        .filter(|path| !allowed.iter().any(|name| path.ends_with(name)))
        .collect()
}

/// Edits and pictures happen in place; gpui's modals are `window.prompt` and a window of its own.
#[test]
fn test_no_view_opens_a_modal_dialog() {
    let modal = ["window.prompt(", "WindowKind::PopUp", "WindowKind::Dialog"];
    assert_eq!(files_with(&modal, &[]), NONE);
}

/// Every picture is a `Picture`, which can't be made without words for it; a flag stands beside its country's or
/// language's name or has it as its hint, and the map's tiles are its ground, whose source the credits line under them names (Python's tile layer had no words
/// either).
#[test]
fn test_every_picture_says_what_it_is() {
    let drawn = [" img(", "(img(", "gpui::img("];
    let allowed = [
        "pictures.rs",
        "flags.rs",
        "languages.rs",
        "map/src/draw/stage.rs",
    ];
    assert_eq!(files_with(&drawn, &allowed), NONE);
}

/// Store names, product tiles and thumbnails took clicks the keyboard could not give. A click on an element given
/// its own `.id(…)` is one the keyboard can't reach; the shared controls take it as well.
#[test]
fn regression_a_click_only_container_is_named_here_with_its_keyboard_alternative() {
    let named = CLICKABLE.map(|(file, _)| file);
    let offenders = sources().into_iter().filter(|(path, code)| {
        let own = code.split(".id(").skip(1).any(|after| {
            let chain = after.split([';', '}']).next().unwrap_or_default();
            chain.contains(".on_click(") && !chain.contains(".track_focus(")
        });
        own && !named.iter().any(|name| path.ends_with(name))
    });
    let offenders: Vec<_> = offenders.map(|(path, _)| path).collect();
    assert_eq!(offenders, NONE);
}

/// A button's colours come from `look`, which knows it is disabled; it has no way to be given others.
#[test]
fn regression_no_button_in_the_ui_sets_a_fixed_colour_next_to_disabled() {
    let buttons = include_str!("../controls/buttons.rs");
    for setter in [
        "pub fn bg(",
        "pub fn color(",
        "pub fn text_color(",
        "Styled for",
    ] {
        assert!(!buttons.contains(setter), "{setter}");
    }
}

#[test]
fn unit_the_clipboard_links_and_file_dialogs_go_through_this_crate() {
    for (call, module) in WAYS_OUT {
        assert_eq!(files_with(&[call], &[module]), NONE, "{call}");
    }
}

/// A cached view doesn't say where its parts are, and the UI tests would miss them.
#[test]
fn unit_no_view_is_cached() {
    assert_eq!(files_with(&[".cached("], &[]), NONE);
}
