/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 14:29:27.011667
+ Revised: 	2026/12/15 14:29:27.011667
*/

//! The floats JSON can't hold in a settings file: Python's `json.dumps` writes `NaN`, `Infinity` and `-Infinity`
//! bare and `json.loads` reads them back, so a file the app wrote with one reads back the same. Inside a string
//! the words are only text.

use super::golden::fixed;
use crate::format::{FormatError, from_bytes, to_text, to_value};
use crate::preferences::Settings;
use crate::python_floats::{marked, shown};
use crate::view_state::WindowSize;
use bounty_board_core::log_capture::logs_at;

/// Settings with a float JSON can't hold in every float setting, and the words in strings.
fn odd_floats() -> Settings {
    let mut s = fixed();
    s.home.label = "NaN Infinity -Infinity \"NaN\" \\ NaN".to_owned();
    (s.home.latitude, s.home.longitude) = (Some(f64::NAN), Some(f64::INFINITY));
    let map = &mut s.view.map;
    (map.center_latitude, map.center_longitude, map.zoom) =
        (Some(f64::NEG_INFINITY), Some(f64::NAN), Some(f64::INFINITY));
    map.regions = Some(vec!["NaN".to_owned(), "-Infinity".to_owned()]);
    let window = &mut s.view.window;
    (window.left, window.top) = (Some(f64::NAN), Some(f64::NEG_INFINITY));
    (window.width, window.height) = (WindowSize::from(f64::INFINITY), WindowSize::from(f64::NAN));
    s
}

fn read(text: &str) -> Settings {
    from_bytes(text.as_bytes()).unwrap_or_else(|error| panic!("{error}: {text}"))
}

#[test]
fn unit_floats_json_cannot_hold_are_written_bare_and_read_back() {
    let text = to_text(&odd_floats());
    for line in [
        r#""latitude": NaN,"#,
        r#""longitude": Infinity"#,
        r#""center_latitude": -Infinity,"#,
        r#""zoom": Infinity,"#,
        r#""width": Infinity,"#,
        r#""height": NaN,"#,
        r#""left": NaN,"#,
        r#""top": -Infinity,"#,
        r#""label": "NaN Infinity -Infinity \"NaN\" \\ NaN","#,
    ] {
        assert!(text.contains(line), "{line} in {text}");
    }
    let back = read(&text);
    assert_eq!(to_text(&back), text);
    assert!(back.home.latitude.is_some_and(f64::is_nan));
    assert_eq!(back.home.longitude, Some(f64::INFINITY));
    assert_eq!(back.view.map.center_latitude, Some(f64::NEG_INFINITY));
    assert!(back.view.window.height.pixels().is_nan());
    assert_eq!(back.home.label, "NaN Infinity -Infinity \"NaN\" \\ NaN");
    assert_eq!(back.view.map.regions, odd_floats().view.map.regions);
}

#[test]
fn unit_a_whole_float_setting_from_a_hand_written_file_reads_too() {
    let text =
        r#"{"home": {"latitude": NaN, "longitude": 7}, "view": {"window": {"width": -Infinity}}}"#;
    let s = read(text);
    assert!(s.home.latitude.is_some_and(f64::is_nan) && s.home.longitude == Some(7.0));
    assert_eq!(s.view.window.width.pixels(), f64::NEG_INFINITY);
    assert_eq!(
        read(r#"{"view": {"window": {"top": null}}}"#)
            .view
            .window
            .top,
        None
    );
}

#[test]
fn unit_a_literal_where_no_float_goes_is_a_value_of_the_wrong_type() {
    let text = r#"{"theme": NaN, "regions": [Infinity], "language": "es"}"#;
    let (s, logged) = logs_at(tracing::Level::WARN, || read(text));
    let defaults = Settings::default();
    assert!(s.theme == defaults.theme && s.regions == defaults.regions && s.language == "es");
    assert!(
        logged.contains("the field /theme holds NaN, a value of the wrong type"),
        "{logged}"
    );
    assert!(
        logged.contains("the field /regions holds [Infinity], "),
        "{logged}"
    );
}

#[test]
fn unit_a_literal_where_an_object_goes_makes_the_file_unreadable() {
    let error = from_bytes(br#"{"view": NaN}"#).err();
    let words = error.as_ref().map(ToString::to_string).unwrap_or_default();
    assert!(matches!(error, Some(FormatError::Shape(_))), "{error:?}");
    assert_eq!(words, "settings /view expects an object, got NaN");
}

#[test]
fn unit_literals_python_does_not_read_stay_unreadable() {
    for text in [
        r#"{"zoom": -NaN}"#,
        r#"{"zoom": nan}"#,
        r#"{"zoom": 1NaN}"#,
        "NaN",
    ] {
        assert!(from_bytes(text.as_bytes()).is_err(), "{text}");
    }
    let marker = r#"{"view": {"window": {"width": {"\u0000python_float": "nan"}}}}"#;
    let (s, logged) = logs_at(tracing::Level::WARN, || read(marker));
    assert_eq!(s.view.window.width, Settings::default().view.window.width);
    assert!(logged.contains("/view/window/width holds "), "{logged}");
    let two = r#"{"view": {"window": {"width": {"\u0000python_float": "NaN", "x": 1}}}}"#;
    assert!(
        logs_at(tracing::Level::WARN, || read(two))
            .1
            .contains("/view/window/width")
    );
    let wrong = r#"{"view": {"map": {"zoom": {"\u0000python_float": "nan"}}}}"#;
    assert!(
        logs_at(tracing::Level::WARN, || read(wrong))
            .1
            .contains("/view/map/zoom")
    );
}

#[test]
fn unit_text_without_literals_is_read_as_it_is() {
    assert!(matches!(
        marked(r#"{"a": 1}"#),
        std::borrow::Cow::Borrowed(_)
    ));
    assert_eq!(
        marked(r#"["NaN", NaN]"#),
        r#"["NaN", {"\u0000python_float":"NaN"}]"#
    );
    assert_eq!(shown(&serde_json::json!(["NaN"])), r#"["NaN"]"#);
    // `to_value` can't hold the literals either: there they are `null`, and nothing is left for the next `null`.
    let value = to_value(&odd_floats());
    assert!(value["home"]["latitude"].is_null());
    assert!(to_text(&Settings::default()).contains(r#""latitude": null,"#));
}
