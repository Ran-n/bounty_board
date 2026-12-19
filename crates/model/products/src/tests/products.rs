/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:51.415729
+ Revised: 	2026/12/15 18:57:23.279224
*/

//! `tests/domain/test_products.py`.

use crate::diff::diff_products;
use crate::products::{
    PRODUCT_CATEGORIES, Product, RELEASE_GRACE_DAYS, StoredProduct, category_label,
    category_label_in, is_announcement, product_changes, release_alert_due, shown_value,
    shown_value_in,
};
use crate::testing::product;
use bounty_board_core::events::FieldChange;
use bounty_board_i18n::Translator;
use jiff::ToSpan;
use jiff::civil::{Date, date};
use proptest::prelude::*;
use std::sync::{Mutex, MutexGuard, PoisonError};

const TODAY: Date = date(2026, 10, 9);
const DECKS: &str = "https://example.test/products/decks/st01-04.php";
const RELEASE: Date = date(2026, 10, 10);

fn days(day: Date, count: i64) -> Date {
    day.checked_add(count.days())
        .unwrap_or_else(|error| panic!("{error}"))
}

fn titled(link: &str, title: &str) -> Product {
    Product {
        link: link.to_owned(),
        title: title.to_owned(),
        ..product()
    }
}

fn stored(id: i64, product: Product) -> StoredProduct {
    StoredProduct { id, product }
}

fn titles(products: &[Product]) -> Vec<&str> {
    products.iter().map(|p| p.title.as_str()).collect()
}

#[test]
fn test_unknown_products_are_added() {
    let eb05 = titled("https://example.test/products/eb05.html", "EB-05");
    let diff = diff_products(&[], &[product(), eb05]);
    assert_eq!(
        titles(&diff.added),
        ["BOOSTER PACK -THE DOMINANCE OF GOD- [OP-18]", "EB-05"]
    );
    assert!(diff.matched.is_empty() && diff.removed.is_empty());
}

#[test]
fn test_same_link_and_title_is_the_same_product_with_its_changes() {
    let old = product();
    let new = Product {
        release_date: Some(date(2026, 12, 4)),
        price: "USD $5.49 per pack".to_owned(),
        ..old.clone()
    };
    let diff = diff_products(&[stored(3, old)], std::slice::from_ref(&new));
    assert!(diff.added.is_empty());
    let [found] = diff.matched.as_slice() else {
        panic!("one match: {:?}", diff.matched)
    };
    assert!(found.key == 3 && found.value == new && !found.restored);
    assert_eq!(
        found.changes,
        [
            FieldChange::new("release_date", "2026-11-20", "2026-12-04"),
            FieldChange::new("price", "USD $4.99 per pack", "USD $5.49 per pack"),
        ]
    );
}

#[test]
fn test_unchanged_product_matches_without_changes() {
    let diff = diff_products(&[stored(1, product())], &[product()]);
    assert!(diff.changed().is_empty() && diff.matched.len() == 1);
}

#[test]
fn test_a_new_title_on_a_link_of_its_own_is_a_rename() {
    let old = Product {
        title: "BOOSTER PACK [OP-18]".to_owned(),
        ..product()
    };
    let diff = diff_products(&[stored(5, old)], &[product()]);
    assert!(diff.added.is_empty());
    assert_eq!(diff.matched[0].key, 5);
    assert_eq!(
        diff.matched[0].changes,
        [FieldChange::new(
            "title",
            "BOOSTER PACK [OP-18]",
            product().title
        )]
    );
}

#[test]
fn test_a_new_title_on_a_shared_link_is_a_new_product() {
    let stored_ones = [
        stored(1, titled(DECKS, "STARTER DECK -Straw Hat Crew- [ST-01]")),
        stored(2, titled(DECKS, "STARTER DECK -Worst Generation- [ST-02]")),
    ];
    let fetched = [
        titled(DECKS, "STARTER DECK -Straw Hat Crew- [ST-01]"),
        titled(DECKS, "[ST-03]"),
    ];
    let diff = diff_products(&stored_ones, &fetched);
    assert_eq!(diff.matched.iter().map(|m| m.key).collect::<Vec<_>>(), [1]);
    assert_eq!(titles(&diff.added), ["[ST-03]"]);
}

#[test]
fn test_two_new_titles_on_one_link_are_both_new_even_with_one_stored_left() {
    let diff = diff_products(
        &[stored(1, titled(DECKS, "old"))],
        &[titled(DECKS, "a"), titled(DECKS, "b")],
    );
    assert!(diff.matched.is_empty());
    assert_eq!(titles(&diff.added), ["a", "b"]);
}

#[test]
fn test_a_product_listed_twice_counts_once() {
    assert_eq!(diff_products(&[], &[product(), product()]).added.len(), 1);
    let diff = diff_products(&[stored(1, product())], &[product(), product()]);
    assert!(diff.matched.len() == 1 && diff.added.is_empty());
}

#[test]
fn test_missing_products_are_never_removed() {
    let diff = diff_products(&[stored(1, product())], &[]);
    assert!(diff.removed.is_empty() && diff.matched.is_empty() && diff.added.is_empty());
}

#[test]
fn test_a_release_date_given_later_is_a_change() {
    let undated = Product {
        release_date: None,
        ..product()
    };
    assert_eq!(
        product_changes(&undated, &product()),
        [FieldChange::new("release_date", "", "2026-11-20")]
    );
}

#[test]
fn test_tags_and_picture_are_not_tracked_changes() {
    let changed = Product {
        image: "https://x.test/new.webp".to_owned(),
        tags: vec!["PREMIUM BANDAI".to_owned()],
        ..product()
    };
    assert!(product_changes(&product(), &changed).is_empty());
}

fn released(on: Option<Date>) -> Product {
    Product {
        release_date: on,
        ..product()
    }
}

#[test]
fn test_upcoming_means_after_today_or_undated() {
    assert!(released(Some(days(TODAY, 1))).is_upcoming(TODAY));
    assert!(released(None).is_upcoming(TODAY));
    assert!(!released(Some(TODAY)).is_upcoming(TODAY));
    assert!(!released(Some(days(TODAY, -1))).is_upcoming(TODAY));
}

/// The app-wide language, held by the one test at a time that reads or changes it (the tests share a process),
/// English when taken and again when let go, as each Python test starts in English.
struct Language(#[expect(dead_code, reason = "held for its lock")] MutexGuard<'static, ()>);

impl Language {
    fn english() -> Self {
        static LOCK: Mutex<()> = Mutex::new(());
        let held = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        bounty_board_i18n::choose("en");
        Self(held)
    }
}

impl Drop for Language {
    fn drop(&mut self) {
        bounty_board_i18n::choose("en");
    }
}

#[test]
fn test_shown_values_follow_the_language() {
    let _english = Language::english();
    assert_eq!(shown_value("release_date", "2026-11-20"), "20 Nov 2026");
    assert_eq!(shown_value("category", "boosters"), "Boosters");
    assert_eq!(shown_value("price", "USD $4.99"), "USD $4.99");
    assert_eq!(shown_value("release_date", ""), "");
    assert_eq!(shown_value("release_date", "soon"), "soon");
    bounty_board_i18n::choose("es");
    assert_eq!(shown_value("category", "decks"), "Barajas");
}

#[test]
fn test_categories_have_labels_and_new_ones_keep_the_site_name() {
    let _english = Language::english();
    let labels: Vec<String> = PRODUCT_CATEGORIES
        .iter()
        .map(|c| category_label(c))
        .collect();
    assert_eq!(labels, ["Boosters", "Decks", "Other"]);
    assert_eq!(category_label("sleeves"), "sleeves");
}

/// A translator of its own shows the same as the app-wide one in its language.
#[test]
fn unit_a_translator_of_its_own_shows_values_in_its_language() {
    let translator = Translator::bundled();
    translator.choose("es");
    assert_eq!(shown_value_in(&translator, "category", "decks"), "Barajas");
    assert_eq!(category_label_in(&translator, "boosters"), "Sobres");
}

fn listed(release: Option<Date>, on: Option<Date>) -> Product {
    Product {
        release_date: release,
        listed_on: on,
        ..product()
    }
}

#[test]
fn test_a_product_put_up_since_the_previous_read_is_news_even_if_out() {
    let previous = date(2026, 10, 1);
    let out = Some(days(TODAY, -30));
    assert!(is_announcement(
        &listed(out, Some(previous)),
        previous,
        TODAY
    ));
    assert!(is_announcement(
        &listed(out, Some(days(previous, -1))),
        previous,
        TODAY
    ));
    let long_ago = listed(None, Some(date(2026, 8, 20)));
    assert!(!is_announcement(&long_ago, previous, TODAY));
}

#[test]
fn test_without_a_listing_day_only_products_not_out_yet_are_news() {
    let previous = date(2026, 10, 1);
    assert!(is_announcement(&released(None), previous, TODAY));
    assert!(is_announcement(&released(Some(TODAY)), previous, TODAY));
    assert!(!is_announcement(
        &released(Some(date(2024, 3, 15))),
        previous,
        TODAY
    ));
}

#[test]
fn test_the_listing_day_is_not_part_of_a_product_s_identity() {
    assert_eq!(listed(product().release_date, Some(TODAY)), product());
    let mut seen = std::collections::HashSet::new();
    seen.insert(product());
    assert!(seen.contains(&listed(product().release_date, Some(TODAY))));
}

#[test]
fn test_the_release_day_alert_is_due_on_the_day_and_for_a_few_days_after() {
    let grace = i64::from(RELEASE_GRACE_DAYS);
    assert!(release_alert_due(RELEASE, RELEASE, days(RELEASE, -5)));
    assert!(release_alert_due(RELEASE, days(RELEASE, grace), RELEASE));
    assert!(!release_alert_due(
        RELEASE,
        days(RELEASE, grace + 1),
        RELEASE
    ));
    assert!(!release_alert_due(
        RELEASE,
        days(RELEASE, -1),
        days(RELEASE, -5)
    ));
}

#[test]
fn test_a_product_first_listed_after_its_release_gets_no_catch_up() {
    assert!(!release_alert_due(
        RELEASE,
        days(RELEASE, 1),
        days(RELEASE, 1)
    ));
}

proptest! {
    /// Whatever is read, every product read lands once, as added or matched, and nothing is removed.
    #[test]
    fn property_every_product_read_is_added_or_matched_once(
        fetched in proptest::collection::vec(("[ab]", "[xyz]"), 0..8),
        kept in proptest::collection::vec(("[ab]", "[xyz]"), 0..4),
    ) {
        let fetched: Vec<Product> = fetched.iter().map(|(l, t)| titled(l, t)).collect();
        let stored_ones: Vec<StoredProduct> =
            kept.iter().zip(1..).map(|((l, t), id)| stored(id, titled(l, t))).collect();
        let diff = diff_products(&stored_ones, &fetched);
        let mut unique: Vec<(&str, &str)> = fetched.iter().map(Product::key).collect();
        unique.sort_unstable();
        unique.dedup();
        prop_assert_eq!(diff.added.len() + diff.matched.len(), unique.len());
        prop_assert!(diff.removed.is_empty());
    }
}

#[test]
fn unit_a_date_the_language_can_t_write_is_shown_as_stored() {
    let broken = Translator::from_sources([("en", r#"{"date": {"date": "%H:%M"}}"#.to_owned())]);
    let (shown, logged) = bounty_board_core::log_capture::logs(|| {
        shown_value_in(&broken, "release_date", "2026-11-20")
    });
    assert_eq!(shown, "2026-11-20");
    assert!(
        logged.contains("the date 2026-11-20 can't be shown"),
        "{logged}"
    );
}

#[test]
fn unit_shown_values_use_the_language_in_use() {
    assert_eq!(
        crate::products::shown_value("price", "USD $4.99"),
        "USD $4.99"
    );
}
