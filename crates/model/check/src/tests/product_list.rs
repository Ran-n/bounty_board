/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:46:01.626086
+ Revised: 	2026/12/20 16:31:47.409386
*/

//! What the Products tab lists and says: the two orders, the filters, the counts, the status line, a product's words
//! and its pictures.

use crate::card_rows::CardBadge;
use crate::header::Tone;
use crate::product_card::{
    picked_at, picture_counter, pictures_of, product_badges, release_text, turned,
};
use crate::product_list::{ProductGroup, ProductList, ProductReading, product_count};
use crate::products::ProductView;
use bounty_board_core::enlarged::Turn;
use bounty_board_core::option_filter::Toggle;
use bounty_board_core::testing::start;
use bounty_board_core::words::Words;
use bounty_board_i18n::Translator;
use bounty_board_products::testing::product;
use bounty_board_products::{Product, ProductDetails};
use bounty_board_settings::view_state::ProductFilters;
use jiff::civil::{Date, date};
use jiff::{ToSpan, tz::TimeZone};

const TODAY: Date = date(2026, 10, 4);

fn speaking(language: &str) -> Translator {
    let translator = Translator::bundled();
    translator.choose(language);
    translator
}

fn view(id: i64, category: &str, release: Option<Date>) -> ProductView {
    let product = Product {
        link: format!("https://example.test/{id}"),
        title: format!("P{id}"),
        category: category.to_owned(),
        release_date: release,
        ..product()
    };
    ProductView {
        id,
        product,
        first_seen: start(),
        last_changed_at: None,
        announced: false,
    }
}

fn products() -> Vec<ProductView> {
    let mut products = vec![
        view(1, "boosters", Some(date(2026, 11, 20))),
        view(2, "boosters", None),
        view(3, "decks", Some(date(2026, 7, 31))),
        view(4, "others", Some(date(2026, 8, 28))),
        view(5, "boosters", Some(date(2026, 10, 30))),
        view(6, "supplies", Some(TODAY)),
    ];
    products[3].product.tags = vec!["Official Shops Exclusive".to_owned()];
    products[2].product.price = "USD $11.99".to_owned();
    products
}

fn list(products: &[ProductView]) -> ProductList {
    let mut list = ProductList::new(&ProductFilters::default());
    list.offer_categories_of(products);
    list
}

fn shown(list: &ProductList, products: &[ProductView]) -> Vec<(ProductGroup, Vec<i64>)> {
    let groups = list.groups(products, TODAY, &speaking("en")).into_iter();
    groups
        .map(|(group, views)| (group, views.iter().map(|v| v.id).collect()))
        .collect()
}

#[test]
fn unit_products_to_come_lead_soonest_first_then_those_out_newest_first() {
    let products = products();
    let expected = [
        (ProductGroup::ComingSoon, vec![5, 1, 2]),
        (ProductGroup::OutNow, vec![6, 4, 3]),
    ];
    assert_eq!(shown(&list(&products), &products), expected);
}

#[test]
fn unit_only_news_ranks_by_when_it_was_first_seen() {
    let mut products = products();
    products[2].first_seen = start() + 48.hours(); // found late, no news
    products[3].announced = true;
    products[4].announced = true;
    products[4].first_seen = start() + 24.hours();
    let mut list = list(&products);
    list.order.switch();
    let expected = [(ProductGroup::RecentlyAnnounced, vec![5, 4, 1, 2, 3, 6])];
    assert_eq!(shown(&list, &products), expected);
    list.upcoming_only = true;
    let expected = [(ProductGroup::RecentlyAnnounced, vec![5, 1, 2])];
    assert_eq!(shown(&list, &products), expected);
}

#[test]
fn unit_products_are_searched_by_title_category_price_and_tag() {
    let products = products();
    let mut list = list(&products);
    for (query, found) in [
        (" p3", vec![3]),
        ("DECKS", vec![3]),
        ("11.99", vec![3]),
        ("shops exclusive", vec![4]),
        ("nothing like this", vec![]),
    ] {
        query.clone_into(&mut list.query);
        let groups = shown(&list, &products).into_iter();
        let ids: Vec<i64> = groups.flat_map(|(_, ids)| ids).collect();
        assert_eq!(ids, found, "{query}");
    }
    "barajas".clone_into(&mut list.query);
    let spanish = list.groups(&products, TODAY, &speaking("es"));
    assert_eq!(
        spanish[0].1[0].id, 3,
        "a category is searched as it is shown"
    );
}

#[test]
fn unit_known_categories_are_offered_first_and_narrow_the_list() {
    let products = products();
    let mut list = list(&products);
    let offered = ["boosters", "decks", "others", "supplies"];
    assert_eq!(list.categories.options(), offered);
    list.categories.toggle(Toggle::All);
    list.categories.toggle(Toggle::Option("supplies"));
    assert_eq!(shown(&list, &products), [(ProductGroup::OutNow, vec![6])]);
}

#[test]
fn unit_the_products_filters_are_left_and_found_the_same() {
    let saved = ProductFilters {
        query: "deck".to_owned(),
        categories: Some(vec!["decks".to_owned()]),
        upcoming_only: true,
        order: "announced".to_owned(),
        open_product: Some(7),
        picked_picture: "https://img.test/a.webp".to_owned(),
    };
    let mut kept = ProductFilters {
        open_product: saved.open_product,
        picked_picture: saved.picked_picture.clone(),
        ..ProductFilters::default()
    };
    ProductList::new(&saved).save_into(&mut kept);
    assert_eq!(kept, saved);
}

#[test]
fn unit_the_count_says_how_many_of_how_many() {
    let en = speaking("en");
    assert_eq!(product_count(4, 4, &en), "4 products");
    assert_eq!(product_count(1, 1, &en), "1 product");
    assert_eq!(product_count(1, 4, &en), "1 of 4 products");
}

#[test]
fn unit_the_status_says_what_is_read_else_what_is_wrong_else_when() {
    let en = speaking("en");
    let words = Words::new(&en, TimeZone::UTC);
    let mut reading = ProductReading::default();
    let says = |reading: &ProductReading| reading.status(start() + 5.minutes(), &words);
    assert_eq!(says(&reading), (String::new(), Tone::Quiet));
    reading.last_read = Some(None);
    let never = "The product list hasn't been read yet.".to_owned();
    assert_eq!(says(&reading), (never, Tone::Quiet));
    reading.last_read = Some(Some(start()));
    let read = "Product list read 5 min ago".to_owned();
    assert_eq!(says(&reading), (read, Tone::Quiet));
    reading.problem = "down ".repeat(60);
    let (text, tone) = says(&reading);
    assert!(text.starts_with("Couldn't read the product list: down") && text.ends_with('…'));
    assert!(text.chars().count() < 200 && tone == Tone::Wrong, "{text}");
    reading.under_way = true;
    let checking = "Reading the product list…".to_owned();
    assert_eq!(says(&reading), (checking, Tone::Quiet));
}

#[test]
fn unit_a_product_is_badged_by_news_countdown_category_and_tags() {
    let mut view = view(1, "decks", Some(date(2026, 10, 7)));
    view.product.tags = vec!["PREMIUM BANDAI".to_owned()];
    let category = CardBadge::Category("decks".to_owned());
    let tag = CardBadge::Other("PREMIUM BANDAI".to_owned());
    let plain = [CardBadge::Countdown(3), category.clone(), tag.clone()];
    assert_eq!(product_badges(&view, start(), TODAY), plain, "no news");
    view.announced = true;
    view.last_changed_at = Some(start());
    view.product.release_date = Some(date(2026, 10, 3));
    let out = [
        CardBadge::New(start()),
        CardBadge::Changed(start()),
        category.clone(),
        tag.clone(),
    ];
    assert_eq!(product_badges(&view, start(), TODAY), out, "no countdown");
    view.product.release_date = None;
    let later = start() + (8 * 24).hours();
    assert_eq!(product_badges(&view, later, TODAY), [category, tag]);
}

#[test]
fn unit_a_release_is_worded_as_to_come_or_past() {
    let en = speaking("en");
    let says = |release| release_text(release, TODAY, &en);
    assert_eq!(says(None), "Release date not announced");
    assert_eq!(says(Some(date(2026, 12, 4))), "Out 04 Dec 2026");
    assert_eq!(says(Some(TODAY)), "Released 04 Oct 2026");
}

#[test]
fn unit_the_page_s_own_pictures_replace_the_list_s() {
    let mut view = view(1, "decks", None);
    let own = ProductDetails {
        pictures: vec!["a".to_owned(), "b".to_owned()],
        ..ProductDetails::default()
    };
    let listed = [view.product.image.clone()];
    assert_eq!(pictures_of(&view, None), listed);
    assert_eq!(pictures_of(&view, Some(&ProductDetails::default())), listed);
    assert_eq!(pictures_of(&view, Some(&own)), own.pictures);
    view.product.image.clear();
    assert!(pictures_of(&view, None).is_empty());
}

#[test]
fn unit_pictures_are_gone_round_from_the_one_picked() {
    let pictures = ["a", "b", "c"].map(str::to_owned);
    let turn = |picked: &str, way| turned(&pictures, picked, way).expect("another");
    assert_eq!(turn("", Turn::Next), "b");
    assert_eq!(turn("c", Turn::Next), "a");
    assert_eq!(turn("a", Turn::Previous), "c");
    assert_eq!(turned(&pictures[..1], "a", Turn::Next), None);
    assert_eq!(
        (picked_at(&pictures, "b"), picked_at(&pictures, "gone")),
        (1, 0)
    );
}

#[test]
fn unit_the_counter_says_which_of_several_pictures_is_shown() {
    let says = |at, total| picture_counter(at, total, &speaking("en"));
    for (at, words) in ["1 / 3", "2 / 3", "3 / 3"].into_iter().enumerate() {
        assert_eq!(says(at, 3).as_deref(), Some(words));
    }
    assert_eq!((says(0, 1), says(0, 0)), (None, None));
}

#[test]
fn unit_every_groups_title_is_in_the_catalog() {
    let titled = [
        (ProductGroup::ComingSoon, "Coming soon"),
        (ProductGroup::OutNow, "Out now"),
        (ProductGroup::RecentlyAnnounced, "Recently announced"),
    ];
    for (group, title) in titled {
        assert_eq!(speaking("en").t(group.key(), &[]), title);
    }
}
