/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:31:15.906767
+ Revised: 	2026/12/15 20:31:34.335200
*/

//! `tests/domain/test_alerts.py`'s product cases: new products, releases and changes in words, with their picture.

use super::words::{at, changes};
use crate::alert::AlertKind;
use crate::text::AlertText;
use bounty_board_core::testing::regional;
use bounty_board_products::testing::product;

fn text() -> AlertText<'static> {
    AlertText::shared()
}

#[test]
fn test_new_product_alert_gives_release_price_and_shops() {
    let tagged = bounty_board_products::Product {
        tags: vec!["PREMIUM BANDAI".to_owned()],
        ..product()
    };
    let a = text().new_product(&tagged);
    assert_eq!(
        (a.kind, a.link.as_str()),
        (AlertKind::NewProduct, product().link.as_str())
    );
    assert_eq!(
        a.headline,
        "NEW PRODUCT: BOOSTER PACK -THE DOMINANCE OF GOD- [OP-18] - 20 Nov 2026"
    );
    for line in [
        "Type: Boosters",
        "Release: 20 Nov 2026",
        "Price: USD $4.99 per pack",
        "Sold at: PREMIUM BANDAI",
    ] {
        assert!(a.detail.contains(line), "{line}");
    }
    assert_eq!((a.regional_id, a.store_event_id), (None, None));
}

#[test]
fn test_new_product_alert_says_when_release_date_and_price_are_unknown() {
    let unknown = bounty_board_products::Product {
        release_date: None,
        price: String::new(),
        ..product()
    };
    let a = text().new_product(&unknown);
    assert!(a.headline.ends_with("release date not announced"));
    assert!(a.detail.contains("Release: release date not announced"));
    assert!(!a.detail.contains("Price:") && !a.detail.contains("Sold at:"));
}

#[test]
fn test_product_release_alerts_say_when_and_point_at_the_product() {
    let soon = text().product_release_soon(7, &product(), 3);
    assert_eq!(
        (soon.kind, soon.product_id),
        (AlertKind::ProductReleaseSoon, Some(7))
    );
    assert_eq!(
        soon.headline,
        format!("SOON (in 3d): {} - 20 Nov 2026", product().title)
    );
    assert!(
        text()
            .product_release_soon(7, &product(), 1)
            .headline
            .contains("TOMORROW")
    );
    let out = text().product_released(7, &product());
    assert_eq!(
        (out.kind, out.product_id),
        (AlertKind::ProductReleased, Some(7))
    );
    assert_eq!(out.link, product().link);
    assert!(out.headline.starts_with("OUT TODAY: ") && out.detail.contains("Release: 20 Nov 2026"));
}

#[test]
fn test_product_changed_alert_shows_values_as_the_user_reads_them() {
    let list = changes(&[
        ("category", "others", "decks"),
        ("release_date", "", "2026-12-04"),
    ]);
    let a = text().product_changed(&product(), &list);
    assert_eq!(a.kind, AlertKind::ProductChanged);
    assert!(a.headline.starts_with("PRODUCT CHANGED: "));
    assert!(a.detail.contains("Category: Other → Decks"), "{}", a.detail);
    assert!(
        a.detail.contains("Release date: (empty) → 04 Dec 2026"),
        "{}",
        a.detail
    );
}

#[test]
fn test_product_alerts_carry_the_product_picture() {
    let changed = text().product_changed(&product(), &changes(&[("price", "", "USD $5")]));
    let made = [
        text().new_product(&product()),
        changed,
        text().product_release_soon(7, &product(), 3),
        text().product_released(7, &product()),
    ];
    assert!(made.iter().all(|a| a.image == product().image));
    let r = regional();
    assert_eq!(text().new_regional(&at(4, &r)).image, "");
    assert_eq!(text().test().image, "");
}
