/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:30.339779
+ Revised: 	2026/12/20 15:45:22.401993
*/

//! The names of an event's facts fit their column, measured in the fonts Windows draws them with.

use crate::store_event::LABEL_WIDTH;
use serde_json::Value;
use std::{fs, path::Path};

/// The `details.*` keys naming the facts in the label column.
const FACT_NAMES: [&str; 6] = [
    "entry_method",
    "registration",
    "format",
    "team",
    "identity",
    "phone",
];
const SIZE: f32 = 12.0;

/// How wide `text` is drawn in the first face of the font file, in logical pixels.
fn text_width(font: &[u8], text: &str) -> f32 {
    let face = ttf_parser::Face::parse(font, 0).expect("the font reads");
    let advance = |letter| {
        let glyph = face.glyph_index(letter).expect("the font has the letter");
        f32::from(face.glyph_hor_advance(glyph).expect("the letter's width"))
    };
    text.chars().map(advance).sum::<f32>() * SIZE / f32::from(face.units_per_em())
}

/// "Téléphone de la boutique" (fr) used to be wider than the 132 px column and wrap.
#[test]
fn regression_every_fact_name_fits_its_column_in_every_language() {
    let locales = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../model/i18n/locales");
    for language in ["en", "es", "gl", "fr", "de", "it", "ja"] {
        let file = if language == "ja" {
            "YuGothM.ttc"
        } else {
            "segoeui.ttf"
        };
        let font = match fs::read(Path::new(r"C:\Windows\Fonts").join(file)) {
            Ok(font) => font,
            // Windows Server installs the Japanese fonts only on demand.
            Err(error) if language == "ja" => {
                eprintln!("{file} is not installed ({error}): the Japanese names are not measured");
                continue;
            }
            Err(error) => panic!("{file}: {error}"),
        };
        let path = locales.join(format!("{language}.json"));
        let catalog: Value = serde_json::from_str(&fs::read_to_string(path).expect("the catalog"))
            .expect("the catalog reads");
        for name in FACT_NAMES {
            let text = catalog["details"][name].as_str().expect("the fact's name");
            let width = text_width(&font, text);
            assert!(
                width <= LABEL_WIDTH,
                "{language}: {text:?} is {width} px wide"
            );
        }
    }
}
