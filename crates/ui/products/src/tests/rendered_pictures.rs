/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 16:30:34.606627
+ Revised: 	2026/12/20 16:31:49.125216
*/

//! Going round a product's pictures and enlarging them, as they are drawn, clicked and typed at: the ported cases of
//! `tests/desktop/test_products.py` and `tests/ui/test_products.py` about them.

use super::{
    demo::{BOOSTER, DECK, THREE},
    pages::DECK_BACK,
    rendered::{DECK_FRONT, drawn, errors, hint, listed, opened, saved, shows_big},
};
use bounty_board_ui_shared::harness::{App, Key, Notches};
use image::{RgbImage, imageops};
use serde_json::{Value, json};

/// Goes back to the list, and checks that nothing went wrong until then.
fn leaves_without_an_error(app: App) {
    app.click("product-back");
    saved(&app, "open_product", &Value::Null);
    assert_eq!(errors(&app), [""; 0]);
    app.close();
}

/// The words drawn as `name`, cut to their own pixels: the same words look the same wherever they are.
fn ink(app: &App, name: &str) -> RgbImage {
    app.hover_at((6.0, 6.0));
    let place = app.state().whole(name).expect("drawn");
    let [left, top, width, height] =
        [place.left, place.top, place.width, place.height].map(|side| side.round() as u32);
    let shown = imageops::crop_imm(&app.picture(), left, top, width, height).to_image();
    let behind = *shown.get_pixel(width - 1, 0);
    let inked = shown
        .enumerate_pixels()
        .filter(|(.., pixel)| **pixel != behind);
    let (across, down): (Vec<_>, Vec<_>) = inked.map(|(x, y, _)| (x, y)).unzip();
    let ends = |places: &[u32]| Some((*places.iter().min()?, *places.iter().max()?));
    let ((left, right), (top, bottom)) = ends(&across).zip(ends(&down)).expect("words");
    imageops::crop_imm(&shown, left, top, right - left + 1, bottom - top + 1).to_image()
}

fn told_counter(app: &App) -> String {
    let state = app.state();
    let words = state.page()["page"]["counter"].as_str();
    words.expect("the counter's words").to_owned()
}

/// Which of `count` thumbnails is drawn as the picked one: its edge is not the others' colour.
fn highlighted(app: &App, count: usize) -> Vec<usize> {
    app.hover_at((6.0, 6.0));
    let (state, shown) = (app.state(), app.picture());
    let edge = |at: usize| {
        let place = state.visible(&format!("product-thumb-{at}"));
        let place = place.expect("in sight");
        let (_, middle) = place.centre();
        *shown.get_pixel(place.left.round() as u32, middle as u32)
    };
    let edges: Vec<_> = (0..count).map(edge).collect();
    let alone = |at: &usize| edges.iter().filter(|edge| **edge == edges[*at]).count() == 1;
    (0..count).filter(alone).collect()
}

#[test]
fn rendered_next_and_the_arrow_keys_go_round_the_pictures() {
    let app = listed();
    opened(&app, 2);
    shows_big(&app, "product-picture-image", DECK_FRONT);
    app.click("product-next");
    shows_big(&app, "product-picture-image", DECK_BACK);
    saved(&app, "picked_picture", &json!(DECK_BACK));
    app.press(Key::Left);
    shows_big(&app, "product-picture-image", DECK_FRONT);
    app.press(Key::Left); // going round
    shows_big(&app, "product-picture-image", DECK_BACK);
    app.click("product-previous");
    shows_big(&app, "product-picture-image", DECK_FRONT);
    leaves_without_an_error(app);
}

#[test]
fn rendered_the_big_picture_enlarges_in_place_and_gets_small_again() {
    let app = listed();
    opened(&app, 2);
    shows_big(&app, "product-picture-image", DECK_FRONT);
    let small = drawn(&app, DECK_FRONT);
    hint(
        &app,
        "product-picture",
        &format!("Product picture of {DECK}\nView bigger"),
    );
    app.click("product-picture");
    shows_big(&app, "product-stage-image", DECK_FRONT);
    let enlarged = drawn(&app, DECK_FRONT);
    assert!(2 * enlarged > 3 * small, "{small}, then {enlarged}");
    assert_eq!(app.state().page()["saved"]["open_product"], 2);
    app.click("product-stage-picture");
    let state = app.wait_for("the small one", |state| {
        state.visible("product-picture").is_some()
    });
    assert_eq!(state.page()["page"]["enlarged"], false);
    leaves_without_an_error(app);
}

#[test]
fn rendered_a_page_with_several_pictures_has_next_previous_and_a_counter() {
    let app = listed();
    opened(&app, 1);
    let state = app.wait_for("the counter", |state| {
        state.visible("product-counter").is_some()
    });
    assert_eq!(state.page()["page"]["pictures"], json!(THREE));
    assert_eq!(state.page()["page"]["at"], 0);
    assert_eq!(state.page()["page"]["counter"], "1 / 3");
    hint(&app, "product-previous", "Previous picture");
    hint(&app, "product-next", "Next picture");
    // One picture alone has neither.
    app.click("product-back");
    saved(&app, "open_product", &Value::Null);
    opened(&app, 4);
    let state = app.state();
    for name in [
        "product-previous",
        "product-next",
        "product-counter",
        "product-thumb-0",
    ] {
        assert!(state.whole(name).is_none(), "{name}");
    }
    assert_eq!(state.page()["page"]["counter"], Value::Null);
    app.close();
}

#[test]
fn rendered_a_thumbnail_shows_its_picture_big_and_the_big_one_enlarges_in_place() {
    let app = listed();
    opened(&app, 1);
    hint(&app, "product-thumb-1", "Show this picture");
    app.click("product-thumb-1");
    shows_big(&app, "product-picture-image", THREE[1]);
    app.click("product-picture");
    shows_big(&app, "product-stage-image", THREE[1]);
    app.click("product-thumb-2"); // still there under the enlarged one
    shows_big(&app, "product-stage-image", THREE[2]);
    app.close();
}

#[test]
fn rendered_the_big_picture_enlarges_in_place_with_next_previous_and_a_counter() {
    let app = listed();
    opened(&app, 1);
    app.click("product-next");
    shows_big(&app, "product-picture-image", THREE[1]);
    let (second, told) = (ink(&app, "product-counter"), told_counter(&app));
    assert_eq!((told.as_str(), highlighted(&app, 3)), ("2 / 3", vec![1]));
    app.click("product-picture");
    shows_big(&app, "product-stage-image", THREE[1]);
    assert_eq!(told_counter(&app), "2 / 3");
    assert!(ink(&app, "product-stage-counter") == second, "2 / 3");
    let state = app.state();
    let label = state.picture("product-stage-image").map(|(_, label)| label);
    assert_eq!(
        label,
        Some(format!("Product picture of {BOOSTER}").as_str())
    );
    for part in ["counter", "next", "previous"] {
        let name = format!("product-stage-{part}");
        assert!(state.visible(&name).is_some(), "{name}");
    }
    app.click("product-stage-next");
    shows_big(&app, "product-stage-image", THREE[2]);
    assert_eq!(told_counter(&app), "3 / 3");
    assert!(ink(&app, "product-stage-counter") != second, "other words");
    app.wheel("product-page", Notches::Down(60)); // the thumbnails are under the picture
    assert_eq!(highlighted(&app, 3), [2]);
    app.wheel("product-page", Notches::Up(60));
    app.press(Key::Left);
    shows_big(&app, "product-stage-image", THREE[1]); // one step, not two
    app.click("product-stage-close");
    shows_big(&app, "product-picture-image", THREE[1]);
    app.close();
}

#[test]
fn rendered_open_in_browser_opens_the_picture_shown() {
    let app = listed();
    opened(&app, 1);
    app.click("product-picture");
    app.click("product-stage-previous");
    saved(&app, "picked_picture", &json!(THREE[2]));
    app.click("product-stage-browser");
    app.wait_for("the browser", |state| state.links() == [THREE[2]]);
    app.close();
}
