/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:32.667270
+ Revised: 	2026/12/21 03:12:52.465361
*/

//! The radius slider: the ported cases of `tests/ui/test_stores.py` about it, and the label that fits in every language.

use super::{
    made_up::{World, around, far},
    support::Shown,
};
use crate::radius::{LABEL_SIZE, LABEL_WIDTH};
use bounty_board_check::store_list::RADIUS_STEPS_KM;
use bounty_board_settings::SettingsRepository;
use bounty_board_stores::testing::{home, store_event};
use gpui::TestAppContext;
use serde_json::Value;
use std::{fs, path::Path};

/// Moves the slider onto `km`; `let go` saves it as a release does.
fn slide_to(shown: &mut Shown<'_>, km: i64, let_go: LetGo) {
    let at = shown.tab.read_with(shown.cx, |tab, _| {
        tab.slider.steps().iter().position(|step| *step == km)
    });
    let at = at.unwrap_or_else(|| panic!("no stop at {km} km"));
    shown.change(|tab, cx| tab.radius_moved(at, cx));
    if let_go == LetGo::Yes {
        shown.change(|tab, cx| tab.radius_picked(at, cx));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LetGo {
    Yes,
    No,
}

fn label(shown: &mut Shown<'_>) -> Value {
    shown.told()["radius"]["label"].take()
}

fn reset(shown: &mut Shown<'_>) -> Value {
    shown.told()["radius"]["reset"].take()
}

#[gpui::test]
fn test_the_radius_slider_filters_the_list_as_it_moves(cx: &mut TestAppContext) {
    let world = around();
    let mut shown = Shown::new(&world, cx);
    assert_eq!(
        (shown.listed(), label(&mut shown)),
        (vec![1, 2], "Within 25 km".into())
    );
    slide_to(&mut shown, 10, LetGo::No);
    assert_eq!(
        (shown.listed(), label(&mut shown)),
        (vec![1], "Within 10 km".into())
    );
    assert_eq!(shown.saved(&world).radius_km, None); // saved only once let go
    slide_to(&mut shown, 150, LetGo::No);
    assert_eq!(shown.listed(), [1, 2, 5]);
}

#[gpui::test]
fn test_letting_go_of_the_slider_remembers_the_radius_and_the_reset_forgets_it(
    cx: &mut TestAppContext,
) {
    let world = around();
    {
        let mut shown = Shown::new(&world, cx);
        assert_eq!(reset(&mut shown), false); // on the radius in settings already
        slide_to(&mut shown, 10, LetGo::Yes);
        assert_eq!(shown.saved(&world).radius_km, Some(10));
        let radius = shown.told()["radius"].take();
        assert_eq!(
            (&radius["reset"], &radius["reset_tip"]),
            (
                &true.into(),
                &"Back to 25 km, the radius in Settings".into()
            )
        );
    }
    let mut again = Shown::new(&world, cx); // a new run
    assert_eq!(
        (again.listed(), label(&mut again)),
        (vec![1], "Within 10 km".into())
    );
    again.change(|tab, cx| tab.radius_reset(cx));
    assert_eq!(
        (again.saved(&world).radius_km, again.listed()),
        (None, vec![1, 2])
    );
    assert_eq!(reset(&mut again), false);
}

#[gpui::test]
fn test_sliding_back_onto_the_radius_in_settings_forgets_the_pick(cx: &mut TestAppContext) {
    let world = around();
    let mut shown = Shown::new(&world, cx);
    slide_to(&mut shown, 50, LetGo::Yes);
    slide_to(&mut shown, 25, LetGo::Yes);
    assert_eq!(shown.saved(&world).radius_km, None);
}

#[gpui::test]
fn test_the_slider_has_a_stop_on_a_radius_typed_in_settings(cx: &mut TestAppContext) {
    let world = around();
    world.settings(|settings| settings.stores.radius_km = 42);
    let mut shown = Shown::new(&world, cx);
    let steps = shown.told()["radius"]["steps"].take();
    assert!(steps.as_array().expect("steps").contains(&42.into()));
    assert_eq!(label(&mut shown), "Within 42 km");
}

#[gpui::test]
fn test_widening_past_the_area_searched_searches_tcg_plus_at_once(cx: &mut TestAppContext) {
    let world = World::new().at_home();
    world.found(vec![super::made_up::Stored::new(store_event(1))]); // 25 km around home
    let mut shown = Shown::new(&world, cx);
    assert_eq!(shown.listed(), [1]);
    slide_to(&mut shown, 10, LetGo::Yes);
    assert!(world.data.searches().is_empty()); // already searched
    slide_to(&mut shown, 150, LetGo::Yes);
    let told = shown.told();
    assert_eq!(told["searching_tcg_plus"], "Searching TCG+…");
    assert_eq!(world.data.searches().last(), Some(&150));
    world.data.search_ends(vec![far()]); // the worker thread's next turn
    shown.refresh(); // the scheduler's listeners refresh the open tab
    assert_eq!(shown.listed(), [1, 5]);
    assert!(shown.told()["searching_tcg_plus"].is_null());
}

#[gpui::test]
fn test_widening_without_a_home_or_with_store_events_off_searches_nothing(cx: &mut TestAppContext) {
    let world = World::new();
    let mut shown = Shown::new(&world, cx);
    slide_to(&mut shown, 150, LetGo::Yes);
    world.settings(|settings| settings.home = home());
    world.settings(|settings| settings.stores.enabled = false);
    slide_to(&mut shown, 300, LetGo::Yes);
    assert!(world.data.searches().is_empty());
    assert!(shown.told()["searching_tcg_plus"].is_null());
}

#[gpui::test]
fn test_the_empty_list_names_the_radius_on_the_slider(cx: &mut TestAppContext) {
    let world = World::new().at_home();
    world.settings(|settings| settings.view.stores.radius_km = Some(75));
    let mut shown = Shown::new(&world, cx);
    let nothing = shown.told()["nothing"].take();
    assert!(
        nothing
            .as_str()
            .expect("words")
            .contains("No store events within 75 km"),
        "{nothing}"
    );
    assert_eq!(world.settings.current().view.stores.radius_km, Some(75));
}

/// How wide `text` is drawn in the first face of the font file, in logical pixels.
fn text_width(font: &[u8], text: &str) -> f32 {
    let face = ttf_parser::Face::parse(font, 0).expect("the font reads");
    let advance = |letter| {
        let glyph = face.glyph_index(letter).expect("the font has the letter");
        f32::from(face.glyph_hor_advance(glyph).expect("the letter's width"))
    };
    text.chars().map(advance).sum::<f32>() * LABEL_SIZE / f32::from(face.units_per_em())
}

/// "A menos de 500 km" (es, gl) used to be wider than its 100 px label and wrap under the slider.
#[test]
fn regression_the_radius_label_fits_on_one_line_in_every_language() {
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
                eprintln!("{file} is not installed ({error}): the Japanese label is not measured");
                continue;
            }
            Err(error) => panic!("{file}: {error}"),
        };
        let path = locales.join(format!("{language}.json"));
        let catalog: Value = serde_json::from_str(&fs::read_to_string(path).expect("the catalog"))
            .expect("the catalog reads");
        let text = catalog["stores"]["radius"].as_str().expect("the label");
        for km in RADIUS_STEPS_KM {
            let shown = text.replace("{km}", &km.to_string());
            let width = text_width(&font, &shown);
            assert!(
                width <= LABEL_WIDTH,
                "{language}: {shown:?} is {width} px wide"
            );
        }
    }
}
