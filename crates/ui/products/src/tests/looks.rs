/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:32:15.683288
+ Revised: 	2026/12/20 16:31:48.618777
*/

//! How the tab looks in every state, against pictures that were looked at.

use super::{
    pages::{ANSWERED, DECK_BACK, Found},
    rendered::{errors, listed, opened, saved},
};
use bounty_board_ui_shared::harness::{App, Appearance, Notches};
use serde_json::json;

const WIDE: f32 = 1180.0;
const NARROW: f32 = 760.0;

/// Compares what is shown with its baselines: dark and light, wide and narrow, and in Spanish, the language with the
/// longest words, at the least width. The pointer is out of the way, and the window is left wide and in English.
fn assert_every_look(app: &App, state: &str) {
    for (look, appearance, language, width) in [
        ("dark", Appearance::Dark, "en", WIDE),
        ("light", Appearance::Light, "en", WIDE),
        ("narrow_dark", Appearance::Dark, "en", NARROW),
        ("narrow_light", Appearance::Light, "en", NARROW),
        ("narrow_spanish", Appearance::Dark, "es", NARROW),
    ] {
        app.resize(width, 820.0);
        app.look("gruvbox", appearance, language);
        app.hover_at((f64::from(width) - 6.0, 6.0));
        app.assert_looks(
            env!("CARGO_MANIFEST_DIR"),
            &format!("products_{state}_{look}"),
        );
    }
    app.resize(WIDE, 820.0);
    app.look("gruvbox", Appearance::Dark, "en");
}

#[test]
fn rendered_products_coming_soon_first() {
    let app = listed();
    assert_eq!(app.state().page()["groups"][0][0], "Coming soon · 3");
    assert_every_look(&app, "soon");
    app.close();
}

#[test]
fn rendered_products_recently_announced_and_filtered() {
    let app = listed();
    app.click("products-order");
    app.click("products-category-decks");
    app.click("products-category-boosters");
    let state = saved(&app, "categories", &json!(["others"]));
    assert_eq!(state.page()["count"], "3 of 12 products");
    assert_every_look(&app, "announced");
    app.close();
}

#[test]
fn rendered_no_product_matches() {
    let app = listed();
    app.click("products-category-*");
    app.wait_for("nothing", |state| {
        state.visible("products-nothing").is_some()
    });
    let nothing = "No products match these filters.";
    assert_eq!(app.state().page()["nothing"], nothing);
    assert_every_look(&app, "no_match");
    app.close();
}

#[test]
fn rendered_no_products_yet() {
    let app = Found::Empty.open();
    app.wait_for("nothing", |state| {
        state.visible("products-nothing").is_some()
    });
    let status = "The product list hasn't been read yet.";
    assert_eq!(app.state().page()["status"], status);
    assert_every_look(&app, "empty");
    app.close();
}

#[test]
fn rendered_products_being_loaded() {
    let app = Found::Loading.open();
    assert_eq!(app.state().page()["loaded"], false);
    assert_every_look(&app, "loading");
    app.close();
}

#[test]
fn rendered_the_first_read_of_the_list_failed() {
    let app = Found::Failed.open();
    let state = app.wait_for("nothing", |state| {
        state.visible("products-nothing").is_some()
    });
    let status = state.page()["status"].as_str().expect("a status");
    assert!(status.starts_with("Couldn't read the product list: Couldn't reach"));
    assert_every_look(&app, "failed");
    app.close();
}

#[test]
fn rendered_the_product_list_being_read() {
    let app = listed();
    app.click("products-check");
    let state = app.wait_for("the read", |state| state.page()["under_way"] == true);
    assert_eq!(state.page()["status"], "Reading the product list…");
    assert_every_look(&app, "checking");
    app.close();
}

#[test]
fn rendered_a_products_page() {
    let app = listed();
    opened(&app, 1);
    app.click("product-thumb-1");
    let state = saved(
        &app,
        "picked_picture",
        &json!("https://img.test/cards.webp"),
    );
    assert_eq!(state.page()["page"]["at"], 1);
    assert_eq!(state.page()["page"]["counter"], "2 / 3");
    copies(&app, 3);
    assert_every_look(&app, "page");
    // Where there is no room beside the pictures, what the page says is under them.
    app.resize(NARROW, 820.0);
    app.wheel("product-page", Notches::Down(60));
    app.wait_for("the page's end", |state| {
        state.visible("product-link").is_some()
    });
    app.hover_at((f64::from(NARROW) - 6.0, 6.0));
    app.assert_looks(env!("CARGO_MANIFEST_DIR"), "products_page_end_narrow_dark");
    app.close();
}

/// Waits until every one of the open product's thumbnails is drawn from its copy.
fn copies(app: &App, count: usize) {
    app.wait_for("the copies", |state| {
        (0..count).all(|at| {
            let thumb = state.picture(&format!("product-thumb-{at}-image"));
            thumb.is_some_and(|(source, _)| !source.starts_with("https:"))
        })
    });
}

#[test]
fn rendered_a_products_picture_enlarged() {
    let app = listed();
    opened(&app, 2);
    copies(&app, 2);
    app.click("product-picture");
    app.wait_for("the picture enlarged", |state| {
        state.visible("product-stage-picture").is_some()
    });
    app.click("product-stage-next");
    let state = saved(&app, "picked_picture", &json!(DECK_BACK));
    assert_eq!(state.page()["page"]["counter"], "2 / 2");
    assert_every_look(&app, "enlarged");
    app.close();
}

#[test]
fn rendered_a_products_page_being_read_and_then_there() {
    let app = Found::Held.open();
    app.wait_for("the products", |state| state.page()["loaded"] == true);
    app.click("product-2");
    app.wait_for("its page", |state| {
        state.visible("product-own-page").is_some()
    });
    assert!(app.state().page()["page"]["details"].is_null());
    assert_every_look(&app, "page_reading");
    app.shortcut(ANSWERED);
    app.wait_for("what it says", |state| {
        !state.page()["page"]["details"].is_null()
    });
    app.close();
}

#[test]
fn rendered_a_products_page_that_cannot_be_read() {
    let app = Found::Unreadable.open();
    app.wait_for("the products", |state| state.page()["loaded"] == true);
    app.click("product-2");
    app.wait_for("why not", |state| {
        state.page()["page"]["problem"].is_string()
    });
    let logged = errors(&app);
    assert!(
        logged.iter().any(|line| line.contains("product page")),
        "{logged:?}"
    );
    assert_every_look(&app, "page_failed");
    app.close();
}

#[test]
fn rendered_a_products_page_without_a_picture() {
    let app = listed();
    opened(&app, 6);
    let state = app.wait_for("the mark in its place", |state| {
        state.visible("product-no-picture").is_some()
    });
    assert_eq!(state.page()["page"]["pictures"], json!([]));
    assert_every_look(&app, "page_no_picture");
    app.close();
}
