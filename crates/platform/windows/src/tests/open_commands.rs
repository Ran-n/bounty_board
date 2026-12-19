/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 00:14:03.017334
+ Revised: 	2026/12/16 00:37:09.641207
*/

//! The program a browser's registry open command runs (`adapters/windows/browsers.py`'s `executable`), held to
//! the Python app's reading by `goldens/open_commands.json`.

use crate::browsers::executable;
use std::path::PathBuf;

#[test]
fn test_open_commands_quoted_and_unquoted() {
    assert_eq!(
        executable(r#""C:\x\firefox.exe" -osint -url "%1""#),
        Some(PathBuf::from(r"C:\x\firefox.exe"))
    );
    assert_eq!(
        executable(r"C:\x\chrome.exe -- %1"),
        Some(PathBuf::from(r"C:\x\chrome.exe"))
    );
    assert_eq!(
        executable(r"C:\Program Files\x\Edge.EXE --single-argument %1"),
        Some(PathBuf::from(r"C:\Program Files\x\Edge.EXE"))
    );
    assert_eq!(executable("rundll32 url.dll,%1"), None);
    assert_eq!(executable("\""), None);
    assert_eq!(executable(""), None);
}

#[test]
fn regression_open_commands_with_letters_that_lowercase_longer_are_cut_as_python_cuts_them() {
    // Python finds `.exe` in the lowercased command and cuts the command itself at that index: `İ` lowercases to
    // two characters, so the cut lands one character late, as it does in the Python app. `K` (Kelvin) lowercases
    // to one byte fewer: counted in characters, never bytes, no cut splits a character.
    assert_eq!(
        executable("C:\\\u{130}\\c.exe -- %1"),
        Some(PathBuf::from("C:\\\u{130}\\c.exe "))
    );
    assert_eq!(
        executable("C:\\\u{130}\u{130}\\b.EXE -x"),
        Some(PathBuf::from("C:\\\u{130}\u{130}\\b.EXE -"))
    );
    assert_eq!(
        executable("C:\\\u{130}\u{130}\\b.EXE"),
        Some(PathBuf::from("C:\\\u{130}\u{130}\\b.EXE")),
        "a cut past the end keeps the whole command"
    );
    assert_eq!(
        executable("C:\\\u{212a}x\\c.exe -- %1"),
        Some(PathBuf::from("C:\\\u{212a}x\\c.exe"))
    );
    assert_eq!(executable("\u{130}.ex"), None);
}

#[test]
fn regression_open_commands_are_stripped_as_python_strips_them() {
    // Python's `str.strip` also strips the separators U+001C-U+001F, and Unicode's spaces.
    assert_eq!(
        executable("\u{1c}C:\\x\\a.exe\u{1f}"),
        Some(PathBuf::from(r"C:\x\a.exe"))
    );
    assert_eq!(
        executable("\u{3000}\"C:\\y\\b.exe\"\u{85}"),
        Some(PathBuf::from(r"C:\y\b.exe"))
    );
}

#[test]
fn golden_open_commands_name_the_same_program_as_the_python_app() {
    let golden: serde_json::Value =
        serde_json::from_str(include_str!("../../goldens/open_commands.json")).unwrap();
    let cases = golden.as_array().unwrap();
    assert!(cases.len() > 10);
    for case in cases {
        let command = case["command"].as_str().unwrap();
        let program = executable(command).map(|path| path.display().to_string());
        assert_eq!(program.as_deref(), case["program"].as_str(), "{command:?}");
    }
}
