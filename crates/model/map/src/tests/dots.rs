/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:31.126204
+ Revised: 	2026/12/16 00:57:01.982331
*/

//! The pin sizes of `tests/ui/test_map_dots.py`: the dot on the venue, the label beside it, the selected look.
//! The colours, tooltip and taps of the drawn pin are the map tab's (phase 3).

use super::assert_approx;
use crate::dots::{DOT, LABEL_GAP, LABEL_PAD, LABEL_SIZE, SELECTED_SCALE};
use crate::{Anchor, LabelBackground, LabelBox, PinBox, Selection, Side, label_width, pin_box};
use bounty_board_core::geo::Coordinates;
use bounty_board_i18n::Translator;

const PORTO: &str = "Porto · 10 OCT";
const PORTO_AT: Coordinates = Coordinates {
    latitude: 41.15,
    longitude: -8.61,
};

fn pin(selection: Selection, side: Side) -> PinBox {
    pin_box(PORTO_AT, selection, Some(PORTO), side)
}

fn label(pin: &PinBox) -> LabelBox {
    pin.label.clone().expect("the pin has a label")
}

#[test]
fn test_the_dot_sits_on_the_coordinate() {
    let marker = pin(Selection::Plain, Side::Right);
    assert_eq!(marker.coordinates, Coordinates::new(41.15, -8.61));
    // The box is centred on the point (Flet's default alignment), so the dot's centre must be the box's.
    assert_eq!(marker.anchor, Anchor::Centre);
    assert_approx(marker.dot_left + marker.dot / 2.0, marker.width / 2.0);
    assert_approx(marker.dot_top + marker.dot / 2.0, marker.height / 2.0);
}

#[test]
fn test_the_label_sits_right_of_the_dot_and_ends_at_the_box_edge() {
    let marker = pin(Selection::Plain, Side::Right);
    let text = label(&marker);
    assert_eq!(text.text, "Porto · 10 OCT");
    assert_approx(text.left, marker.dot_left + marker.dot + LABEL_GAP);
    assert_approx(text.left + text.width, marker.width);
    assert_eq!(text.width, label_width(PORTO));
}

#[test]
fn test_a_label_on_the_left_starts_at_the_box_edge_and_ends_before_the_dot() {
    let marker = pin(Selection::Plain, Side::Left);
    let text = label(&marker);
    assert_eq!(text.left, 0.0);
    assert_approx(text.left + text.width + LABEL_GAP, marker.dot_left);
    assert_approx(marker.dot_left + marker.dot / 2.0, marker.width / 2.0);
}

#[test]
fn test_a_pin_without_a_label_is_just_the_dot() {
    for marker in [
        pin_box(PORTO_AT, Selection::Plain, None, Side::Right),
        pin_box(PORTO_AT, Selection::Plain, Some(""), Side::Right),
    ] {
        assert_eq!(marker.label, None);
        assert_eq!((marker.width, marker.height), (DOT, DOT));
    }
}

#[test]
fn test_the_selected_pin_is_bigger_and_its_label_takes_the_pin_colour() {
    let (plain, chosen) = (
        pin(Selection::Plain, Side::Right),
        pin(Selection::Selected, Side::Right),
    );
    assert_eq!(plain.dot, DOT);
    assert_approx(chosen.dot, DOT * SELECTED_SCALE);
    assert_approx(chosen.glyph, 10.0 * SELECTED_SCALE);
    assert_eq!(label(&chosen).background, LabelBackground::PinFill);
    assert_eq!(label(&plain).background, LabelBackground::Map);
}

/// The label's weight (semibold) in the window's Windows font.
const SEGOE_UI_SEMIBOLD: &str = "C:/Windows/Fonts/seguisb.ttf";
/// The window's font for Japanese.
const YU_GOTHIC: &str = "C:/Windows/Fonts/YuGothM.ttc";

/// How wide `text` is drawn in `font` at the label's size: the glyphs' advances. A character the font lacks, or a
/// glyph without an advance, fails the test rather than measuring as nothing.
fn drawn_width(font: &ttf_parser::Face<'_>, text: &str) -> f64 {
    let units: u32 = text
        .chars()
        .map(|c| {
            let glyph = font
                .glyph_index(c)
                .unwrap_or_else(|| panic!("the font has no glyph for {c:?} in {text:?}"));
            let advance = font
                .glyph_hor_advance(glyph)
                .unwrap_or_else(|| panic!("the font's glyph for {c:?} has no advance"));
            u32::from(advance)
        })
        .sum();
    f64::from(units) * LABEL_SIZE / f64::from(font.units_per_em())
}

fn samples(translator: &Translator, language: &str) -> Vec<String> {
    (1..=12)
        .flat_map(|month| {
            let date = jiff::civil::date(2026, month, 28);
            let day = translator
                .format_date(date.into(), "day_month")
                .expect("a day needs no time")
                .to_uppercase();
            let mut texts = vec![
                format!("Porto · {day}"),
                format!("Mönchengladbach · {day} +12"),
            ];
            if language == "ja" {
                texts.push(format!("東京 · {day}"));
            }
            texts
        })
        .collect()
}

/// Widths were counted as if every character were Latin, so a Japanese day ("10月28日") was drawn wider than its
/// fixed-width label and clipped.
///
/// Python skips it where the Windows fonts are missing; here it is reported as ignored off Windows, and on Windows
/// (whose every install ships both fonts) a missing font fails it rather than passing unchecked.
#[test]
#[cfg_attr(not(windows), ignore = "needs the Windows fonts")]
fn regression_a_label_is_never_narrower_than_the_window_draws_it() {
    let read = |path: &str| {
        std::fs::read(path).unwrap_or_else(|error| panic!("needs the Windows font {path}: {error}"))
    };
    let (segoe, yu) = (read(SEGOE_UI_SEMIBOLD), read(YU_GOTHIC));
    let segoe = ttf_parser::Face::parse(&segoe, 0).expect("Segoe UI Semibold");
    let yu = ttf_parser::Face::parse(&yu, 0).expect("Yu Gothic");
    let translator = Translator::bundled();
    for (language, _) in bounty_board_i18n::LANGUAGES {
        translator.choose(language);
        let font = if language == "ja" { &yu } else { &segoe };
        for text in samples(&translator, language) {
            assert!(
                drawn_width(font, &text) <= label_width(&text) - 2.0 * LABEL_PAD,
                "{language}: {text}"
            );
        }
    }
}
