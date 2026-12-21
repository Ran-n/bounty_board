/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:32:15.973043
+ Revised: 	2026/12/21 00:28:46.480860
*/

//! The tab as it is drawn, clicked and typed in: the ported cases of `tests/desktop/test_products.py`, and those of
//! `tests/ui/test_products.py` about what is drawn.

use super::{
    demo::{BOOSTER, DECK},
    pages::{CHECKED, Found, colour_of},
};
use bounty_board_ui_shared::harness::{App, Key, Notches, State};
use serde_json::{Value, json};

pub const DECK_FRONT: &str = "https://img.test/st36.webp";

/// The tab with its twelve products read.
pub fn listed() -> App {
    let app = Found::Listed.open();
    app.wait_for("the products", |state| state.page()["loaded"] == true);
    app
}

/// Clicks on a product's tile, and waits until its own page was read.
pub fn opened(app: &App, id: i64) {
    app.click(&format!("product-{id}"));
    saved(app, "open_product", &json!(id));
    app.wait_for("the product's page", |state| {
        !state.page()["page"]["details"].is_null()
    });
}

pub fn saved(app: &App, what: &str, value: &Value) -> State {
    app.wait_for(what, |state| state.page()["saved"][what] == *value)
}

/// How many pixels on screen are of the colour of the picture at `url`, which scaling it may change a little.
fn pixels_of(app: &App, url: &str) -> usize {
    let colour = colour_of(url);
    let close = |pixel: [u8; 3]| {
        let mut parts = pixel.into_iter().zip(colour);
        parts.all(|(shown, drawn)| shown.abs_diff(drawn) <= 3)
    };
    let shown = app.picture();
    shown.pixels().filter(|pixel| close(pixel.0)).count()
}

/// Waits until the picture at `url` is on screen, and gives how much of it there is. The pointer is out of the way: what
/// is under it is tinted.
pub fn drawn(app: &App, url: &str) -> usize {
    app.hover_at((6.0, 6.0));
    app.wait_for(url, |_| pixels_of(app, url) > 5000);
    pixels_of(app, url)
}

/// Waits until the picture shown big is the one at `url`, drawn from its copy.
pub fn shows_big(app: &App, picture: &str, url: &str) {
    let copy = url.rsplit('/').next().expect("a name");
    let copy = copy.replace(".webp", ".png");
    app.wait_for("the picture's copy", |state| {
        let source = state.picture(picture).map(|(source, _)| source);
        source.is_some_and(|source| source.ends_with(&copy))
    });
    drawn(app, url);
}

/// What went wrong in the window: everything it logged above INFO, and a panic's words. A page has no log file, so
/// [`App::log`] is empty: it logs to its error output.
pub fn errors(app: &App) -> Vec<String> {
    let said = std::fs::read_to_string(app.home().join("stderr.txt")).expect("its error output");
    let level = |line: &str| {
        line.split_whitespace()
            .nth(1)
            .unwrap_or_default()
            .to_owned()
    };
    let wrong = said.lines().filter(|line| !line.trim().is_empty());
    let wrong = wrong.filter(|line| !["INFO", "DEBUG", "TRACE"].contains(&level(line).as_str()));
    wrong.map(str::to_owned).collect()
}

fn titles(state: &State) -> Vec<&str> {
    let groups = state.page()["groups"].as_array().expect("the groups");
    let titles = groups.iter().map(|group| group[0].as_str());
    titles.map(|title| title.expect("a title")).collect()
}

pub fn hint(app: &App, over: &str, expected: &str) {
    app.hover(over);
    app.wait_for(expected, |state| state.hints() == [expected]);
}

#[test]
fn rendered_the_pictures_saved_for_each_product_are_shown() {
    let app = listed();
    let state = app.state();
    let label = format!("Product picture of {BOOSTER}");
    let (source, told) = state.picture("product-1-picture").expect("a picture");
    assert!(source.ends_with("op18.png"), "{source}");
    assert_eq!(told, label);
    drawn(&app, "https://img.test/op18.webp");
    app.close();
}

/// A picture nobody saved yet is shown from its address.
#[test]
fn rendered_a_picture_without_a_copy_is_shown_from_its_address() {
    const ADDRESS: &str = "https://img.test/op18.webp";
    let app = Found::Unsaved.open();
    drawn(&app, ADDRESS);
    let state = app.state();
    let source = state.picture("product-1-picture").map(|(source, _)| source);
    assert_eq!(source, Some(ADDRESS));
    app.close();
}

#[test]
fn rendered_a_category_chip_hides_its_products_and_is_saved() {
    let app = listed();
    assert!(app.state().visible("product-2").is_some());
    app.click("products-category-decks");
    let state = saved(&app, "categories", &json!(["boosters", "others"]));
    assert!(state.visible("product-2").is_none());
    app.click("products-category-decks");
    let state = saved(&app, "categories", &Value::Null);
    assert!(state.visible("product-2").is_some());
    app.close();
}

#[test]
fn rendered_the_order_and_upcoming_only_are_saved() {
    let app = listed();
    let tip = "Click to order by: Recently announced";
    hint(&app, "products-order", tip);
    app.click("products-order");
    let state = saved(&app, "order", &json!("announced"));
    assert_eq!(titles(&state), ["Recently announced · 12"]);
    app.hover("products-category-*");
    hint(
        &app,
        "products-order",
        "Click to order by: Coming soon first",
    );
    app.click("products-order");
    let state = saved(&app, "order", &json!("coming_soon"));
    assert_eq!(titles(&state), ["Coming soon · 3", "Out now · 9"]);
    app.click("products-upcoming");
    let state = saved(&app, "upcoming_only", &json!(true));
    assert_eq!(titles(&state), ["Coming soon · 3"]);
    app.click("products-upcoming");
    let state = saved(&app, "upcoming_only", &json!(false));
    assert_eq!(titles(&state).len(), 2);
    app.close();
}

#[test]
fn rendered_the_search_is_saved() {
    let app = listed();
    let search = |text: &str| {
        app.click("products-search");
        app.wait_for("the keyboard in the search box", |state| {
            state.page()["searching"] == true
        });
        app.shortcut("ctrl-a");
        if text.is_empty() {
            app.press(Key::Delete);
        } else {
            app.type_text(text);
        }
        app.wait_for("the query", |state| state.page()["query"] == text);
        app.press(Key::Enter);
        saved(&app, "query", &json!(text))
    };
    let state = search("deck");
    assert_eq!(state.page()["count"], "1 of 12 products");
    assert!(state.visible("product-1").is_none());
    let state = search("");
    assert_eq!(state.page()["count"], "12 products");
    app.close();
}

#[test]
fn rendered_a_card_opens_the_products_page_and_back_returns() {
    let app = listed();
    hint(&app, "product-2", DECK);
    opened(&app, 2);
    let state = app.state();
    assert!(state.visible("product-title").is_some() && state.visible("products-list").is_none());
    shows_big(&app, "product-picture-image", DECK_FRONT);
    hint(&app, "product-back", "Back to all products");
    app.click("product-back");
    let state = saved(&app, "open_product", &Value::Null);
    assert!(state.visible("products-list").is_some());
    app.close();
}

/// Back returns to where the list was left, and the next product's page starts at its top.
#[test]
fn rendered_back_returns_to_where_the_list_was_left() {
    let app = listed();
    app.wheel("products-list", Notches::Down(60));
    let state = app.wait_for("the last tile", |state| {
        state.visible("product-7").is_some()
    });
    let place = state.whole("product-7").expect("drawn").top;
    opened(&app, 7);
    app.click("product-back");
    let state = saved(&app, "open_product", &Value::Null);
    let back = state.whole("product-7").expect("drawn").top;
    assert!((place - back).abs() < 1.0, "{place} and {back}");
    app.close();
}

#[test]
fn rendered_check_products_reads_the_list_again() {
    let app = listed();
    hint(&app, "products-check", "Read the official product list now");
    app.click("products-check");
    let state = app.wait_for("the read", |state| state.page()["under_way"] == true);
    assert_eq!(state.page()["checks"], 1);
    app.click("products-check"); // off while the list is read
    app.shortcut(CHECKED);
    let state = app.wait_for("its end", |state| state.page()["under_way"] == false);
    assert_eq!(state.page()["status"], "Product list read just now");
    assert_eq!(state.page()["checks"], 1);
    app.close();
}

/// Every control of the filters whole in sight, and none over another: a row that could not be laid out once drew the
/// tab as a grey box.
#[test]
fn rendered_no_wrapping_row_holds_an_expanding_control() {
    for (found, under) in [
        (Found::Empty, "products-nothing"),
        (Found::Listed, "products-list"),
    ] {
        let app = found.open();
        app.wait_for("the list", |state| state.visible(under).is_some());
        for width in [1180.0, 760.0] {
            app.resize(width, 820.0);
            let state = app.state();
            let controls = ["search", "order", "upcoming", "check"];
            for control in controls.map(|name| format!("products-{name}")) {
                let whole = state.whole(&control).expect("drawn");
                let seen = state.visible(&control).expect("in sight");
                assert!(whole.width >= 30.0 && whole.height >= 20.0, "{control}");
                assert!(
                    (seen.width - whole.width).abs() < 0.5,
                    "{control} at {width}"
                );
            }
        }
        app.close();
    }
}

#[test]
fn rendered_every_tile_has_the_same_height_and_a_big_picture() {
    let app = listed();
    let state = app.state();
    let number = |name: &str| name.strip_prefix("product-")?.parse::<i64>().ok();
    let tiles: Vec<i64> = state.names().into_iter().filter_map(number).collect();
    assert!(tiles.len() >= 4, "{tiles:?}");
    for id in tiles {
        let tile = state.whole(&format!("product-{id}")).expect("drawn");
        assert!((tile.height - 374.0).abs() < 3.0, "{id}: {tile:?}");
        let name = if id == 6 { "no-picture" } else { "picture" };
        let picture = state.whole(&format!("product-{id}-{name}")).expect("drawn");
        assert!((picture.height - 204.0).abs() < 1.0, "{id}: {picture:?}");
    }
    app.close();
}

#[test]
fn rendered_a_product_without_any_picture_shows_a_placeholder_icon_in_the_list_and_on_its_page() {
    let app = listed();
    let state = app.state();
    assert!(state.visible("product-6-no-picture").is_some());
    assert!(state.picture("product-6-picture").is_none());
    opened(&app, 6);
    let state = app.state();
    assert!(state.visible("product-no-picture").is_some());
    assert!(state.picture("product-picture-image").is_none());
    app.close();
}

#[test]
fn rendered_product_page_opens_it_in_the_browser() {
    let url = "https://example.test/products/op18.html";
    let app = listed();
    opened(&app, 1);
    hint(&app, "product-link", url);
    app.click("product-link");
    app.wait_for("the browser", |state| state.links() == [url]);
    app.close();
}

#[test]
fn rendered_a_badge_hints_since_when() {
    let app = listed();
    hint(&app, "product-4-badge-0", "First seen 04 Oct 2026 12:00");
    app.close();
}

/// As many tiles side by side as the window has room for.
#[test]
fn rendered_tiles_stand_side_by_side_where_there_is_room() {
    let app = listed();
    for (width, columns) in [(760.0, 2), (1180.0, 3), (1400.0, 4)] {
        app.resize(width, 820.0);
        let state = app.wait_for("the tiles", |state| state.page()["columns"] == columns);
        let [first, second] =
            [5, 1].map(|id| state.whole(&format!("product-{id}")).expect("drawn"));
        assert!((first.top - second.top).abs() < 1.0 && first.left < second.left);
        assert!(
            (first.width - second.width).abs() < 1.5,
            "{width}: {first:?}, {second:?}"
        );
    }
    app.close();
}
