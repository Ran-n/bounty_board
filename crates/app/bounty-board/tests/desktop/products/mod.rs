/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:30:50.030054
+ Revised: 	2026/12/22 11:23:11.135708
*/

//! The Products tab in the whole window, on the demo world: the list, a product's own page read from the site, the
//! filters and the list read again, as a person uses them; what was open is there again after a restart.

use super::{again, assert_every_look, on_tab, saved};
use bounty_board::demo::outside::asked;
use bounty_board_ui_shared::harness::{App, State};
use serde_json::{Value, json};
use std::path::Path;

const STARTER: &str = "STARTER DECK -SEA EMPERORS- [ST-30]";
const STARTER_PAGE: &str = "https://example.test/products/st30.html";
const STARTER_BACK: &str = "https://example.test/img/st30-back.webp";

/// The tab with the product list read.
fn listed() -> App {
    let app = on_tab("products");
    app.wait_for("the products", |state| tab(state)["loaded"] == true);
    app
}

fn tab(state: &State) -> &Value {
    &state.page()["shown"]
}

/// How often the made-up site was asked for `what` of the products.
fn reads(home: &Path, what: &str) -> usize {
    let asked = asked(home).into_iter();
    asked
        .filter(|(port, said)| port == "product list" && said == what)
        .count()
}

/// How often the made-up site was asked for its events: once a check.
fn reads_of_the_site(home: &Path) -> usize {
    let asked = asked(home).into_iter();
    asked
        .filter(|(port, said)| port == "site" && said == "the events list")
        .count()
}

#[test]
fn test_shell_has_a_products_tab() {
    let app = super::App::drawn(super::app());
    let state = app.state();
    assert_eq!(state.page()["tabs"][3], "Products");
    app.click("tab-products");
    app.wait_for("the products", |state| tab(state)["loaded"] == true);
    app.close();
}

#[test]
fn rendered_the_products_tab_shows_the_product_list() {
    let app = listed();
    let state = app.state();
    let groups = json!([
        [
            "Coming soon · 2",
            [STARTER, "BOOSTER PACK -THE DOMINANCE OF GOD- [OP-18]"]
        ],
        ["Out now · 1", ["OFFICIAL CARD SLEEVE 15"]],
    ]);
    assert_eq!(tab(&state)["groups"], groups);
    let starter = &tab(&state)["products"][STARTER];
    assert_eq!(
        starter["badges"],
        json!(["CHANGED", "in 26d", "Decks", "NEW"])
    );
    assert_eq!(starter["price"], "USD $9.99");
    assert_eq!(
        tab(&state)["categories"],
        json!(["Boosters", "Decks", "Other"])
    );
    assert_every_look(&app, "products/listed");
    app.close();
}

/// A tile opens the product's page, whose details are read from the site the first time; the picture picked and the
/// open page are remembered, and Back goes to the list again.
#[test]
fn rendered_a_products_page_is_read_from_the_site_and_is_there_after_a_restart() {
    let app = listed();
    app.click("product-2");
    let state = app.wait_for("the page read", |state| {
        tab(state)["page"]["details"].is_object()
    });
    let page = &tab(&state)["page"];
    assert_eq!(page["title"], STARTER);
    assert_eq!(page["counter"], "1 / 2");
    let facts = json!([["Contents", "51 cards, 10 DON!! cards"]]);
    assert_eq!(page["details"]["facts"], facts);
    assert_eq!(reads(app.home(), STARTER_PAGE), 1);
    assert_every_look(&app, "products/page");
    app.click("product-next");
    app.wait_for("the back of the box saved", |_| {
        saved(app.home())["view"]["products"]["picked_picture"] == STARTER_BACK
    });
    let app = again(app);
    let state = app.wait_for("the page again", |state| {
        tab(state)["page"]["details"].is_object()
    });
    assert_eq!(state.page()["tab"], "products");
    assert_eq!(tab(&state)["page"]["counter"], "2 / 2");
    assert_eq!(reads(app.home(), STARTER_PAGE), 2, "read once a session");
    app.click("product-back");
    app.wait_for("the list", |state| tab(state)["page"].is_null());
    app.wait_for("the list saved", |_| {
        saved(app.home())["view"]["products"]["open_product"].is_null()
    });
    app.close();
}

/// A category chip hides its products and Upcoming only the released ones, both saved; Check products reads the list
/// again without the rest of a check.
#[test]
fn rendered_the_products_filters_are_saved_and_check_products_reads_the_list_again() {
    let app = listed();
    app.click("products-category-boosters");
    app.wait_for("no boosters", |state| {
        let picked = tab(state)["picked"].as_array().cloned().unwrap_or_default();
        !picked.is_empty() && !picked.contains(&json!("boosters"))
    });
    app.click("products-upcoming");
    let state = app.wait_for("the starter deck alone", |state| {
        tab(state)["upcoming"] == true && tab(state)["count"] == "1 of 3 products"
    });
    assert_eq!(
        tab(&state)["groups"],
        json!([["Coming soon · 1", [STARTER]]])
    );
    app.wait_for("both saved", |_| {
        let view = &saved(app.home())["view"]["products"];
        view["upcoming_only"] == true && view["categories"].is_array()
    });
    let before = reads(app.home(), "the product list");
    let checks = reads_of_the_site(app.home());
    app.click("products-check");
    // The site is read before the tab says so: what it says once done is waited for, not only the read.
    app.wait_for("the list read again", |state| {
        reads(app.home(), "the product list") > before
            && tab(state)["under_way"] == false
            && tab(state)["status"] == "Product list read just now"
    });
    assert_eq!(reads_of_the_site(app.home()), checks, "no other check");
    app.close();
}
