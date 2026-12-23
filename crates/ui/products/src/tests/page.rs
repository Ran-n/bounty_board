/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:32:15.749316
+ Revised: 	2026/12/20 16:31:48.750570
*/

//! A product's own page: the ported cases of `tests/ui/test_products.py` about opening, reading and leaving it.

use super::{
    demo::{BOOSTER, DECK, THREE, booster_page, four, link, many, pictured},
    made_up::{Page, World},
    support::{Shown, back, open, page, page_read, settle, tab, titles, told, wait},
};
use bounty_board_core::{
    failures::SourceError,
    log_capture::{logs, logs_at},
    pictures::ImageSource,
};
use bounty_board_products::ProductDetails;
use bounty_board_settings::SettingsRepository;
use gpui::{TestAppContext, VisualTestContext};
use serde_json::{Value, json};
use std::{
    cell::Cell,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

const DECK_PAGE: i64 = 2;

fn says(world: &World, name: &str, said: Page) {
    world
        .data
        .with(|model| model.pages.insert(link(name), said));
}

/// A page that says one thing.
fn rarities() -> ProductDetails {
    ProductDetails {
        facts: vec![("Rarities".to_owned(), "Leader Card x 1".to_owned())],
        ..ProductDetails::default()
    }
}

#[gpui::test]
fn test_clicking_a_tile_opens_its_page_with_details_and_pictures(cx: &mut TestAppContext) {
    let world = World::listed();
    world.data.knows(&link("op18"), booster_page()); // already read this session: no wait
    let (tab, cx) = tab(&world, cx);
    open(&tab, 1, cx);
    let page = page(&tab, cx);
    assert_eq!(page["title"], BOOSTER);
    assert_eq!(page["details"]["lead"], json!(["The 18th Booster Pack!"]));
    assert_eq!(
        page["details"]["facts"][0],
        json!(["Contents", "127+1 types in total"])
    );
    assert_eq!(page["details"]["notes"][0], "*The illustration may differ.");
    assert_eq!(page["product"]["release"], "Out 04 Dec 2026");
    let moved = "Release date: 20 Nov 2026 → 04 Dec 2026";
    assert_eq!(page["history"], json!([moved]));
    // The page's own pictures, the list's copy left out.
    assert_eq!(page["pictures"], json!(THREE));
    assert_eq!(world.data.with(|model| model.pages_read.len()), 0);
}

#[gpui::test]
fn test_a_page_without_pictures_shows_the_list_picture_alone(cx: &mut TestAppContext) {
    let world = World::listed();
    world.data.knows(&link("eb05"), ProductDetails::default());
    let (tab, cx) = tab(&world, cx);
    open(&tab, 4, cx);
    assert_eq!(
        page(&tab, cx)["pictures"],
        json!(["https://img.test/eb05.webp"])
    );
}

#[gpui::test]
fn test_the_open_product_is_remembered_and_the_arrow_comes_back(cx: &mut TestAppContext) {
    let world = World::listed();
    world.data.knows(&link("eb05"), ProductDetails::default());
    let (first, cx) = tab(&world, cx);
    open(&first, 4, cx);
    let saved = || world.settings.current().view.products.open_product;
    assert_eq!(saved(), Some(4));
    let (again, cx) = tab(&world, cx);
    assert!(!page(&again, cx).is_null());
    back(&again, cx);
    assert_eq!((page(&again, cx), saved()), (Value::Null, None));
    assert_eq!(titles(&again, cx).len(), 4);
}

/// The made-up model fails a read made on the window's thread.
#[gpui::test]
fn test_a_product_page_is_read_in_the_background(cx: &mut TestAppContext) {
    let world = World::listed();
    says(&world, "st36", Page::Says(rarities()));
    let (tab, cx) = tab(&world, cx);
    open(&tab, DECK_PAGE, cx);
    page_read(&tab, cx);
    let facts = page(&tab, cx)["details"]["facts"].take();
    assert_eq!(facts, json!([["Rarities", "Leader Card x 1"]]));
    back(&tab, cx);
    open(&tab, DECK_PAGE, cx);
    let read = world.data.with(|model| model.pages_read.clone());
    assert_eq!(read, [link("st36")], "once");
}

#[gpui::test]
fn test_an_unreadable_product_page_says_why_and_is_tried_again(cx: &mut TestAppContext) {
    let world = World::listed();
    says(
        &world,
        "sleeve042",
        Page::Fails(SourceError::Unreachable("page down".to_owned())),
    );
    let (tab, cx) = tab(&world, cx);
    open(&tab, 3, cx);
    page_read(&tab, cx);
    let why = "Couldn't reach the One Piece site. Check the internet connection and try again in a while.";
    assert_eq!(page(&tab, cx)["problem"], why);
    let asked = || world.data.with(|model| model.pages_read.len());
    super::support::read(&tab, cx);
    assert_eq!(asked(), 1, "not again by itself");
    says(&world, "sleeve042", Page::Says(rarities()));
    open(&tab, 3, cx); // opening again tries again
    wait("the page", cx, |cx| !page(&tab, cx)["details"].is_null());
    assert_eq!(
        (asked(), page(&tab, cx)["problem"].take()),
        (2, Value::Null)
    );
}

/// Only the site's own errors were caught: any other ended the thread with "Reading the product page…" for good.
#[gpui::test]
fn regression_an_unexpected_error_reading_a_product_page_is_logged_and_shown(
    cx: &mut TestAppContext,
) {
    let world = World::listed();
    says(&world, "st36", Page::Panics);
    let (tab, cx) = tab(&world, cx);
    let ((), log) = logs(|| {
        open(&tab, DECK_PAGE, cx);
        page_read(&tab, cx);
    });
    let expected = "Something went wrong inside the app. The details are in the log.";
    assert_eq!(page(&tab, cx)["problem"], expected);
    let logged = format!("product page {} failed: KeyError: facts", link("st36"));
    assert!(log.contains(&logged), "{log}");
}

#[gpui::test]
fn test_an_opened_page_s_pictures_are_saved(cx: &mut TestAppContext) {
    let world = World::listed();
    says(&world, "st36", Page::Says(pictured(&THREE[..2])));
    let (tab, cx) = tab(&world, cx);
    open(&tab, DECK_PAGE, cx);
    page_read(&tab, cx);
    // And drawn from their copies from then on.
    wait("the copies", cx, |cx| {
        let drawn = |url: &str| tab.read_with(cx, |tab, _| tab.image(url));
        let copies = THREE[..2].iter().map(|&url| (url, drawn(url)));
        let mut copies: Vec<_> = copies.collect();
        copies.retain(|(url, image)| *image != ImageSource::File(world.data.copy_of(url)));
        copies.is_empty()
    });
    assert!(
        world
            .data
            .with(|model| THREE[..2].iter().all(|&url| model.saved.contains(url)))
    );
}

#[gpui::test]
fn test_a_product_without_any_picture_shows_a_placeholder_icon_in_the_list_and_on_its_page(
    cx: &mut TestAppContext,
) {
    let (tab, cx) = tab(&World::new(many(), PathBuf::new()), cx);
    open(&tab, 6, cx);
    page_read(&tab, cx);
    assert_eq!(page(&tab, cx)["pictures"], json!([]));
}

#[gpui::test]
fn test_reopening_the_open_product_keeps_the_picked_picture(cx: &mut TestAppContext) {
    let world = World::listed();
    world.data.knows(&link("op18"), pictured(&THREE));
    let (tab, cx) = tab(&world, cx);
    let picked =
        |cx: &mut VisualTestContext| tab.read_with(cx, |tab, _| tab.open.picked().to_owned());
    open(&tab, 1, cx);
    tab.update(cx, |tab, cx| tab.pick(THREE[1].to_owned(), cx));
    open(&tab, 1, cx);
    assert_eq!(picked(cx), THREE[1]);
    open(&tab, 4, cx);
    assert_eq!(picked(cx), "", "another product's is its first");
    tab.update(cx, |tab, cx| tab.pick(THREE[1].to_owned(), cx));
    back(&tab, cx);
    assert_eq!(picked(cx), "");
}

/// How often the tab asked to be drawn from now on.
fn drawings(tab: &Shown, cx: &mut VisualTestContext) -> Rc<Cell<usize>> {
    let drawn = Rc::new(Cell::new(0));
    let count = Rc::clone(&drawn);
    cx.update(|_, cx| {
        cx.observe(tab, move |_, _| count.set(count.get() + 1))
            .detach()
    });
    drawn
}

#[gpui::test]
fn test_a_page_read_for_a_product_no_longer_open_is_not_drawn(cx: &mut TestAppContext) {
    let world = World::listed();
    says(&world, "st36", Page::Says(rarities()));
    world.data.with(|model| model.held = true);
    let (tab, cx) = tab(&world, cx);
    open(&tab, DECK_PAGE, cx);
    back(&tab, cx);
    let drawn = drawings(&tab, cx);
    world.data.let_go();
    let known = |tab: &crate::ProductsTab| tab.pages.details(&link("st36")).is_some();
    wait("the page", cx, |cx| tab.read_with(cx, |tab, _| known(tab)));
    assert_eq!(drawn.get(), 0);
}

#[gpui::test]
fn test_a_page_read_after_the_window_closed_is_logged_and_its_pictures_not_saved(
    cx: &mut TestAppContext,
) {
    let world = World::listed();
    says(&world, "st36", Page::Says(pictured(&THREE[..1])));
    world.data.with(|model| model.held = true);
    let (tab, cx) = tab(&world, cx);
    open(&tab, DECK_PAGE, cx);
    drop(tab);
    cx.update(|window, _| window.remove_window());
    world.data.let_go();
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut log = String::new();
    while !log.contains("product page") || !log.contains("not shown: its window is closed") {
        assert!(Instant::now() < deadline, "only logged {log:?}");
        std::thread::sleep(Duration::from_millis(2));
        log += &logs_at(tracing::Level::INFO, || cx.run_until_parked()).1;
    }
    assert!(world.data.with(|model| model.saved.is_empty()));
}

/// A page shows no changes until its own are read: never another product's.
#[gpui::test]
fn unit_a_page_never_shows_another_products_changes(cx: &mut TestAppContext) {
    let world = World::new(four(), PathBuf::new());
    world.data.with(|model| {
        model.changes.insert(1, vec![super::demo::moved()]);
    });
    let (tab, cx) = tab(&world, cx);
    open(&tab, 1, cx);
    assert!(!page(&tab, cx)["history"].is_null());
    tab.update(cx, |tab, cx| tab.open_product(Some(DECK_PAGE), cx));
    assert_eq!(page(&tab, cx)["history"], Value::Null);
    settle(&tab, cx);
    assert_eq!(page(&tab, cx)["history"], json!([]));
    assert_eq!(told(&tab, cx)["page"]["title"], DECK);
}
