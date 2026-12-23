/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:32:15.615580
+ Revised: 	2026/12/20 15:32:15.615580
*/

//! What the tab lists and remembers: the ported cases of `tests/ui/test_products.py` about the list.

use super::{
    demo::{BOOSTER, DECK, EXTRA, SLEEVES, four, link, many},
    made_up::World,
    support::{Shown, groups, read, settle, tab, titles, told},
};
use crate::ProductsTab;
use bounty_board_check::ProductView;
use bounty_board_core::{
    failures::SourceError, log_capture::logs, option_filter::Toggle, pictures::ImageSource,
    store::StoreError, testing::start,
};
use bounty_board_products::{Product, testing::product};
use bounty_board_settings::{LoadProblem, Settings, SettingsRepository, ViewState};
use bounty_board_ui_shared::{fields::InputEvent, messages::messages, tab::Tab};
use gpui::{TestAppContext, VisualTestContext};
use jiff::{ToSpan, civil::date};
use serde_json::{Value, json};
use std::{path::PathBuf, rc::Rc};

fn search(tab: &Shown, text: &str, cx: &mut VisualTestContext) {
    let field = tab.read_with(cx, |tab, _| tab.search.clone());
    field.update(cx, |field, cx| {
        field.set_text(text, cx);
        cx.emit(InputEvent::Changed);
    });
    cx.run_until_parked();
}

fn leave_search(tab: &Shown, event: InputEvent, cx: &mut VisualTestContext) {
    let field = tab.read_with(cx, |tab, _| tab.search.clone());
    field.update(cx, |_, cx| cx.emit(event));
    cx.run_until_parked();
}

fn switch_order(tab: &Shown, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| tab.change(|list| list.order.switch(), cx));
}

fn upcoming_only(tab: &Shown, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| {
        tab.change(|list| list.upcoming_only = true, cx)
    });
}

fn toggle(tab: &Shown, category: &str, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| {
        tab.change(|list| list.categories.toggle(Toggle::of(category)), cx);
    });
}

fn badges(tab: &Shown, title: &str, cx: &mut VisualTestContext) -> Vec<String> {
    let badges = told(tab, cx)["products"][title]["badges"].take();
    serde_json::from_value(badges).expect("the tile's badges")
}

/// One product first seen at the start.
fn only(product: Product) -> ProductView {
    ProductView {
        id: 1,
        product,
        first_seen: start(),
        last_changed_at: None,
        announced: false,
    }
}

#[gpui::test]
fn test_empty_list_says_how_to_read_it_and_stays_bounded(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(Vec::new(), PathBuf::new()), cx);
    let told = told(&tab, cx);
    let nothing = told["nothing"].as_str().expect("words for an empty list");
    assert!(nothing.starts_with("No products yet. Click Check products"));
    assert_eq!(told["status"], "The product list hasn't been read yet.");
}

#[gpui::test]
fn test_coming_soon_first_then_out_now_newest_first(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::listed(), cx);
    let titled =
        |title: &str, tiles: [&str; 2]| (title.to_owned(), tiles.map(str::to_owned).into());
    let expected = [
        titled("Coming soon · 2", [BOOSTER, EXTRA]),
        titled("Out now · 2", [SLEEVES, DECK]),
    ];
    assert_eq!(groups(&tab, cx), expected);
    let told = told(&tab, cx);
    assert_eq!(told["count"], "4 products");
    let of = |title: &str, what: &str| told["products"][title][what].clone();
    assert_eq!(of(BOOSTER, "release"), "Out 04 Dec 2026");
    assert_eq!(of(EXTRA, "release"), "Release date not announced");
    assert_eq!(of(DECK, "release"), "Released 31 Jul 2026");
    assert_eq!(of(DECK, "price"), "USD $11.99");
    assert_eq!(badges(&tab, DECK, cx), ["Decks"]);
    assert_eq!(
        badges(&tab, SLEEVES, cx),
        ["Other", "Official Shops Exclusive"]
    );
}

#[gpui::test]
fn test_a_render_keeps_the_grids_and_tiles_so_they_are_not_sent_again(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::listed(), cx);
    let before = tab.read_with(cx, |tab, _| Rc::clone(&tab.grid.rows));
    search(&tab, "", cx);
    tab.read_with(cx, |tab, _| assert!(Rc::ptr_eq(&before, &tab.grid.rows)));
}

#[gpui::test]
fn test_cards_are_reused_between_renders(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::listed(), cx);
    let before = tab.read_with(cx, |tab, _| Rc::clone(&tab.grid.rows));
    read(&tab, cx);
    tab.read_with(cx, |tab, _| assert!(Rc::ptr_eq(&before, &tab.grid.rows)));
}

#[gpui::test]
fn test_new_and_changed_badges(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::listed(), cx);
    // The extra booster only: the first read is not news.
    assert_eq!(badges(&tab, EXTRA, cx), ["NEW", "Boosters"]);
    assert!(badges(&tab, BOOSTER, cx).contains(&"CHANGED".to_owned()));
    for title in [BOOSTER, DECK, SLEEVES] {
        assert!(
            !badges(&tab, title, cx).contains(&"NEW".to_owned()),
            "{title}"
        );
    }
    for title in [EXTRA, DECK, SLEEVES] {
        assert!(
            !badges(&tab, title, cx).contains(&"CHANGED".to_owned()),
            "{title}"
        );
    }
}

#[gpui::test]
fn test_search_finds_titles_tags_and_categories(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::listed(), cx);
    search(&tab, "shops exclusive", cx);
    assert_eq!(titles(&tab, cx), [SLEEVES]);
    assert_eq!(told(&tab, cx)["count"], "1 of 4 products");
    search(&tab, "decks", cx);
    assert_eq!(titles(&tab, cx), [DECK]);
    search(&tab, "nothing like this", cx);
    assert_eq!(
        told(&tab, cx)["nothing"],
        "No products match these filters."
    );
}

#[gpui::test]
fn test_category_chips_filter_and_are_remembered(cx: &mut TestAppContext) {
    let world = World::listed();
    let (first, cx) = tab(&world, cx);
    assert_eq!(
        told(&first, cx)["categories"],
        json!(["Boosters", "Decks", "Other"])
    );
    toggle(&first, "*", cx);
    toggle(&first, "decks", cx);
    assert_eq!(titles(&first, cx), [DECK]);
    let saved = world.settings.current().view.products.categories.clone();
    assert_eq!(saved, Some(vec!["decks".to_owned()]));
    let (again, cx) = tab(&world, cx);
    assert_eq!(titles(&again, cx), [DECK]);
}

#[gpui::test]
fn test_upcoming_only_is_remembered(cx: &mut TestAppContext) {
    let world = World::listed();
    let (first, cx) = tab(&world, cx);
    upcoming_only(&first, cx);
    let expected = [(
        "Coming soon · 2".to_owned(),
        vec![BOOSTER.to_owned(), EXTRA.to_owned()],
    )];
    assert_eq!(groups(&first, cx), expected);
    assert!(world.settings.current().view.products.upcoming_only);
    let (again, cx) = tab(&world, cx);
    assert_eq!(groups(&again, cx), expected);
}

#[gpui::test]
fn test_search_is_saved_with_the_other_filters(cx: &mut TestAppContext) {
    let world = World::listed();
    let (first, cx) = tab(&world, cx);
    let saved = || world.settings.current().view.products.query.clone();
    search(&first, "sleeves", cx);
    assert_eq!(saved(), "", "not at every letter");
    leave_search(&first, InputEvent::Submitted, cx);
    assert_eq!(saved(), "sleeves");
    search(&first, "deck", cx);
    leave_search(&first, InputEvent::Left, cx);
    assert_eq!(saved(), "deck");
    let (again, cx) = tab(&world, cx);
    assert_eq!(told(&again, cx)["query"], "deck");
    assert_eq!(titles(&again, cx), [DECK]);
}

#[gpui::test]
fn test_recently_announced_order_is_remembered(cx: &mut TestAppContext) {
    let world = World::listed();
    let (first, cx) = tab(&world, cx);
    assert_eq!(told(&first, cx)["order"], "coming_soon");
    switch_order(&first, cx);
    // The newest first, then in the site's order.
    let order = [EXTRA, BOOSTER, DECK, SLEEVES].map(str::to_owned);
    let expected = [("Recently announced · 4".to_owned(), order.to_vec())];
    assert_eq!(groups(&first, cx), expected);
    assert_eq!(world.settings.current().view.products.order, "announced");
    let (again, cx) = tab(&world, cx);
    assert_eq!(groups(&again, cx), expected);
}

/// An old product a later read finds (the site listed it again, an earlier read missed it) isn't news.
#[gpui::test]
fn test_an_old_product_found_later_is_not_ranked_as_announced(cx: &mut TestAppContext) {
    let world = World::listed();
    world.clock.advance(6.hours());
    let old = Product {
        link: link("op06"),
        title: "OP-06".to_owned(),
        release_date: Some(date(2024, 3, 15)),
        ..product()
    };
    let late = ProductView {
        id: 5,
        first_seen: start() + 6.hours(),
        ..only(old)
    };
    let listing: Vec<ProductView> = four().into_iter().chain([late]).collect();
    world.data.with(|model| model.listing = Ok(listing));
    let (tab, cx) = tab(&world, cx);
    switch_order(&tab, cx);
    assert_eq!(titles(&tab, cx), [EXTRA, BOOSTER, DECK, SLEEVES, "OP-06"]);
}

#[gpui::test]
fn test_upcoming_only_still_applies_in_announced_order(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::listed(), cx);
    switch_order(&tab, cx);
    upcoming_only(&tab, cx);
    assert_eq!(titles(&tab, cx), [EXTRA, BOOSTER]);
}

#[gpui::test]
fn test_the_order_button_switches_back(cx: &mut TestAppContext) {
    let world = World::listed();
    let (tab, cx) = tab(&world, cx);
    switch_order(&tab, cx);
    switch_order(&tab, cx);
    assert_eq!(world.settings.current().view.products.order, "coming_soon");
    assert_eq!(groups(&tab, cx)[0].0, "Coming soon · 2");
}

#[gpui::test]
fn test_release_day_shows_today(cx: &mut TestAppContext) {
    let today = Product {
        release_date: Some(date(2026, 10, 4)),
        ..product()
    };
    let title = today.title.clone();
    let (tab, cx) = tab(&World::new(vec![only(today)], PathBuf::new()), cx);
    assert!(badges(&tab, &title, cx).contains(&"TODAY".to_owned()));
    assert_eq!(groups(&tab, cx)[0].0, "Out now · 1");
}

#[gpui::test]
fn test_check_products_reads_the_list_on_its_own(cx: &mut TestAppContext) {
    let world = World::new(Vec::new(), PathBuf::new());
    let (tab, cx) = tab(&world, cx);
    tab.update(cx, ProductsTab::check_now);
    let reading = told(&tab, cx);
    assert_eq!(
        (&reading["under_way"], &reading["status"]),
        (&json!(true), &json!("Reading the product list…"))
    );
    world.data.with(|model| {
        assert_eq!(model.checks, 1);
        model.checking = false; // the check's end
        model.last_read = Some(start());
        model.listing = Ok(four());
    });
    read(&tab, cx);
    let told = told(&tab, cx);
    assert_eq!(
        (&told["under_way"], &told["status"]),
        (&json!(false), &json!("Product list read just now"))
    );
    assert!(titles(&tab, cx).contains(&BOOSTER.to_owned()));
}

#[gpui::test]
fn test_a_failed_read_says_why(cx: &mut TestAppContext) {
    let world = World::new(Vec::new(), PathBuf::new());
    let down = SourceError::Unreachable("products down".to_owned());
    world.data.with(|model| model.problem = Some(down));
    let (tab, cx) = tab(&world, cx);
    let expected = "Couldn't read the product list: Couldn't reach the One Piece site. Check the internet connection \
                    and try again in a while.";
    assert_eq!(told(&tab, cx)["status"], expected);
}

#[gpui::test]
fn test_tiles_show_the_saved_picture_once_there_is_one(cx: &mut TestAppContext) {
    let world = World::listed();
    let (tab, cx) = tab(&world, cx);
    let url = "https://img.test/op18.webp";
    let image = |cx: &mut VisualTestContext| tab.read_with(cx, |tab, _| tab.image(url));
    assert_eq!(image(cx), ImageSource::Url(url.to_owned()));
    world.data.with(|model| model.saved.insert(url.to_owned()));
    read(&tab, cx);
    assert_eq!(image(cx), ImageSource::File(world.data.copy_of(url)));
}

#[gpui::test]
fn test_a_product_no_longer_listed_goes_back_to_the_list(cx: &mut TestAppContext) {
    let world = World::listed();
    let mut change = |settings: &mut Settings| settings.view.products.open_product = Some(999);
    world
        .settings
        .update(&mut change)
        .expect("settings that save");
    let (tab, cx) = tab(&world, cx);
    assert_eq!(told(&tab, cx)["page"], Value::Null);
    assert_eq!(titles(&tab, cx).len(), 4);
}

/// The big picture went back to the first one on the next start.
#[gpui::test]
fn regression_the_picture_picked_on_a_product_is_remembered(cx: &mut TestAppContext) {
    const PICKED: &str = "https://example.test/b.png";
    let world = World::listed();
    let (first, cx) = tab(&world, cx);
    first.update(cx, |tab, cx| {
        tab.open_product(Some(1), cx);
        tab.pick(PICKED.to_owned(), cx);
    });
    settle(&first, cx);
    assert_eq!(
        world.settings.current().view.products.picked_picture,
        PICKED
    );
    let (again, cx) = tab(&world, cx);
    again.read_with(cx, |tab, _| assert_eq!(tab.open.picked(), PICKED));
    again.update(cx, |tab, cx| tab.open_product(None, cx)); // back on the list: nothing to remember
    settle(&again, cx);
    assert_eq!(world.settings.current().view.products.picked_picture, "");
}

#[gpui::test]
fn unit_what_is_shown_is_remembered_when_the_window_goes(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::listed(), cx);
    search(&tab, "booster", cx);
    tab.update(cx, |tab, cx| tab.open_product(Some(4), cx));
    settle(&tab, cx);
    let mut view = ViewState::default();
    tab.read_with(cx, |tab, _| tab.save_into(&mut view));
    assert_eq!(view.products.query, "booster");
    assert_eq!(view.products.open_product, Some(4));
    assert_eq!(view.tab, ViewState::default().tab);
}

fn said(cx: &mut VisualTestContext) -> Vec<String> {
    let messages = cx.update(|_, cx| messages(cx));
    messages.read_with(cx, |messages, _| {
        let texts = messages.texts().into_iter();
        texts.map(|(_, text)| text.to_owned()).collect()
    })
}

#[gpui::test]
fn unit_a_filter_that_cannot_be_saved_is_taken_back_and_says_why(cx: &mut TestAppContext) {
    let world = World::listed();
    let (tab, cx) = tab(&world, cx);
    *world.settings.problem.lock().expect("the problem") = Some(LoadProblem::Locked);
    let before = told(&tab, cx);
    toggle(&tab, "*", cx);
    switch_order(&tab, cx);
    upcoming_only(&tab, cx);
    assert_eq!(told(&tab, cx), before);
    assert!(
        said(cx)
            .iter()
            .any(|text| text.starts_with("Could not save the setting:"))
    );
    // A page opens all the same: it is what was clicked, saved or not.
    tab.update(cx, |tab, cx| tab.open_product(Some(2), cx));
    settle(&tab, cx);
    assert_eq!(told(&tab, cx)["page"]["title"], DECK);
}

#[gpui::test]
fn unit_a_failed_read_of_the_app_s_own_data_is_told_and_leaves_the_tiles(cx: &mut TestAppContext) {
    let world = World::listed();
    let (tab, cx) = tab(&world, cx);
    let before = groups(&tab, cx);
    let broken = StoreError::Failed("disk I/O error".to_owned());
    world.data.with(|model| model.listing = Err(broken));
    let ((), log) = logs(|| read(&tab, cx));
    assert!(
        log.contains("reading the products failed: the database failed: disk I/O error"),
        "{log}"
    );
    assert_eq!(groups(&tab, cx), before);
    assert_eq!(said(cx).len(), 1);
}

#[gpui::test]
fn unit_the_list_goes_to_its_top_for_another_list_and_stays_for_the_same(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(many(), PathBuf::new()), cx);
    let down = gpui::ListOffset {
        item_ix: 1,
        offset_in_item: gpui::px(5.0),
    };
    let row = |cx: &mut VisualTestContext| {
        tab.read_with(cx, |tab, _| tab.grid.scroll.logical_scroll_top().item_ix)
    };
    tab.update(cx, |tab, _| tab.grid.scroll.scroll_to(down));
    read(&tab, cx);
    assert_eq!(row(cx), 1);
    switch_order(&tab, cx);
    assert_eq!(row(cx), 0);
}
