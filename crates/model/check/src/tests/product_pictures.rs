/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:08.873330
+ Revised: 	2026/12/19 22:51:08.873330
*/

//! `ProductPictures` (Python's `tests/application/test_product_pictures.py`): local copies of the list's pictures
//! and of the pictures on product pages read this session; and the prize pictures as a background lookup
//! (`test_prize_pictures.py`'s scheduler case, which this crate builds).

use super::support::WAIT;
use super::world::World;
use bounty_board_core::pictures::{ImageSource, PictureFiles};
use bounty_board_core::stop::StopSignal;
use bounty_board_core::testing::{REG_URL, page, regional};
use bounty_board_events::testing::PICTURES;
use bounty_board_products::testing::product;
use bounty_board_products::{Product, ProductDetails};
use std::collections::BTreeSet;

const PAGE_PICTURES: [&str; 2] = ["https://img.test/box.webp", "https://img.test/cards.webp"];

fn eb05() -> Product {
    Product {
        link: "https://example.test/products/eb05.html".to_owned(),
        title: "EB-05".to_owned(),
        release_date: None,
        ..product()
    }
}

fn listed(w: &World, products: &[Product]) {
    w.product_source.returns(products);
    w.products.read().unwrap();
}

#[test]
fn test_every_listed_picture_is_saved_once() {
    let w = World::new();
    listed(&w, &[product(), eb05()]);
    let files = &w.product_picture_files;
    // both share the fake's picture URL
    assert_eq!(
        w.product_pictures.fill_missing(&StopSignal::new()).unwrap(),
        1
    );
    assert_eq!(files.downloaded(), [product().image]);
    assert_eq!(
        w.product_pictures.fill_missing(&StopSignal::new()).unwrap(),
        0,
        "already saved"
    );
    assert_eq!(files.downloaded(), [product().image]);
}

#[test]
fn test_pictures_of_pages_read_this_session_are_saved_too() {
    let w = World::new();
    listed(&w, &[product()]);
    let details = ProductDetails {
        pictures: PAGE_PICTURES.map(str::to_owned).to_vec(),
        ..ProductDetails::default()
    };
    w.product_source.details(&product().link, Ok(details));
    w.products.details(&product().link).unwrap();
    w.product_pictures.fill_missing(&StopSignal::new()).unwrap();
    let saved = w.product_picture_files.saved.lock().unwrap().clone();
    let expected: BTreeSet<String> = [product().image.as_str(), PAGE_PICTURES[0], PAGE_PICTURES[1]]
        .map(str::to_owned)
        .into();
    assert_eq!(saved, expected);
}

#[test]
fn test_a_broken_picture_is_skipped_and_tried_again_later() {
    let w = World::new();
    listed(&w, &[product()]);
    w.product_picture_files.fail(&product().image);
    assert_eq!(
        w.product_pictures.fill_missing(&StopSignal::new()).unwrap(),
        0
    );
    w.product_picture_files.failing.lock().unwrap().clear();
    assert_eq!(
        w.product_pictures.fill_missing(&StopSignal::new()).unwrap(),
        1
    );
}

#[test]
fn test_downloads_stop_when_told() {
    let w = World::new();
    let stop = StopSignal::new();
    stop.set();
    let urls = PAGE_PICTURES.map(str::to_owned);
    assert_eq!(w.product_pictures.save(urls, Some(&stop)), 0);
    assert!(w.product_picture_files.downloaded().is_empty());
}

#[test]
fn test_the_saved_copy_is_shown_once_there_is_one() {
    let w = World::new();
    let url = PAGE_PICTURES[0];
    assert_eq!(
        w.product_pictures.image(url),
        ImageSource::Url(url.to_owned())
    );
    assert!(!w.product_pictures.has(url));
    w.product_pictures.save([url.to_owned()], None);
    let saved = w.product_picture_files.local_path(url).unwrap();
    assert_eq!(w.product_pictures.image(url), ImageSource::File(saved));
    assert!(w.product_pictures.has(url));
}

#[test]
fn test_product_pictures_are_a_background_lookup_after_checks() {
    let w = World::new();
    listed(&w, &[product()]);
    w.scheduler.start_lookups();
    assert!(w.scheduler.wait_for_lookups(WAIT));
    assert_eq!(w.product_picture_files.downloaded(), [product().image]);
}

#[test]
fn test_background_lookups_save_prize_pictures() {
    let w = World::new();
    w.site.pages(&[page(REG_URL)]);
    w.site.regionals(REG_URL, &[regional()]);
    w.run_check();
    w.scheduler.start_lookups();
    assert!(w.scheduler.wait_for_lookups(WAIT));
    let every = PICTURES.iter().flat_map(|(_, urls)| urls.iter());
    for url in every {
        assert!(w.picture_files.has(url), "{url}");
    }
}
