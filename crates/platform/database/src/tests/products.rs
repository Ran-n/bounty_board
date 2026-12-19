/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:17.004280
+ Revised: 	2026/12/19 23:00:07.602410
*/

//! The product list, its tags and history.

use super::{Scratch, assert_integrity, committed, failing, ok, only, statements, t0, t1};
use bounty_board_core::diff::{Diff, Match};
use bounty_board_core::events::FieldChange;
use bounty_board_core::store::{StoreError, UnitOfWork};
use bounty_board_products::diff::diff_products;
use bounty_board_products::ports::Products;
use bounty_board_products::products::{Product, StoredProduct};
use bounty_board_products::testing::product;
use jiff::Timestamp;
use jiff::civil::date;
use std::collections::BTreeMap;

/// Stores a read of the list that found `products`; returns the stored products.
pub(crate) fn product_diff(
    scratch: &Scratch,
    products: &[Product],
    now: Timestamp,
) -> Vec<StoredProduct> {
    committed(scratch, |work| {
        let stored = ok(work.products().stored());
        ok(work
            .products()
            .apply_diff(&diff_products(&stored, products), now, &[]));
        ok(work.products().stored())
    })
}

fn tagged(tags: &[&str]) -> Product {
    Product {
        tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
        ..product()
    }
}

#[test]
fn test_product_last_change_is_per_field() {
    let scratch = Scratch::new();
    let id = only(product_diff(&scratch, &[product()], t0())).id;
    let moved = Product {
        release_date: Some(date(2026, 12, 4)),
        ..product()
    };
    product_diff(&scratch, &[moved], t1());
    let mut work = scratch.work();
    assert_eq!(
        ok(work.products().last_change(id, "release_date")),
        Some(t1())
    );
    assert_eq!(ok(work.products().last_change(id, "price")), None);
}

#[test]
fn test_products_round_trip_with_tags_in_order() {
    let scratch = Scratch::new();
    let set = Product {
        title: "Set".to_owned(),
        release_date: None,
        price: String::new(),
        ..tagged(&["North America Exclusive", "PREMIUM BANDAI"])
    };
    let stored = product_diff(&scratch, &[product(), set.clone()], t0());
    assert_eq!(
        stored.iter().map(|s| s.product.clone()).collect::<Vec<_>>(),
        vec![product(), set.clone()]
    );
    let mut work = scratch.work();
    assert_eq!(ok(work.products().last_read()), Some(t0()));
    let tracked = ok(work.products().tracked());
    assert_eq!(tracked.len(), 2);
    let (first, second) = (&tracked[0], &tracked[1]);
    assert!(first.first_seen == t0() && first.last_changed_at.is_none() && second.product == set);
    assert!(!first.announced && !second.announced);
}

#[test]
fn test_product_changes_and_new_tags_are_kept() {
    let scratch = Scratch::new();
    let id = only(product_diff(&scratch, &[product()], t0())).id;
    let moved = Product {
        release_date: Some(date(2026, 12, 4)),
        ..tagged(&["Official Shops Exclusive"])
    };
    product_diff(&scratch, std::slice::from_ref(&moved), t1());
    let mut work = scratch.work();
    let tracked = only(ok(work.products().tracked()));
    assert!(
        tracked.product == moved
            && tracked.first_seen == t0()
            && tracked.last_changed_at == Some(t1())
    );
    let change = FieldChange::new("release_date", "2026-11-20", "2026-12-04");
    assert_eq!(ok(work.products().changes(id)), vec![(t1(), change)]);
    assert_eq!(ok(work.products().last_read()), Some(t1()));
}

#[test]
fn test_a_renamed_product_keeps_its_id_and_records_the_title() {
    let scratch = Scratch::new();
    let old = Product {
        title: "BOOSTER PACK [OP-18]".to_owned(),
        ..product()
    };
    let stored = only(product_diff(&scratch, &[old], t0()));
    let renamed = only(product_diff(&scratch, &[product()], t1()));
    assert!(renamed.id == stored.id && renamed.product.title == product().title);
    assert_eq!(
        ok(scratch.work().products().changes(stored.id))[0].1.field,
        "title"
    );
}

#[test]
fn test_repeated_tags_are_stored_once() {
    let scratch = Scratch::new();
    let stored = only(product_diff(
        &scratch,
        &[tagged(&["PREMIUM BANDAI", "PREMIUM BANDAI"])],
        t0(),
    ));
    assert_eq!(stored.product.tags, vec!["PREMIUM BANDAI"]);
}

#[test]
fn test_link_and_title_are_unique_together() {
    let scratch = Scratch::new();
    product_diff(&scratch, &[product()], t0());
    let error = failing(&scratch, |work| {
        work.products()
            .apply_diff(&diff_products(&[], &[product()]), t1(), &[])
    });
    assert_integrity(&error);
}

#[test]
fn test_no_products_means_no_read_yet() {
    let scratch = Scratch::new();
    let mut work = scratch.work();
    assert_eq!(ok(work.products().last_read()), None);
    assert!(ok(work.products().tracked()).is_empty() && ok(work.products().stored()).is_empty());
}

#[test]
fn test_announced_products_are_remembered() {
    let scratch = Scratch::new();
    let news = Product {
        title: "EB-05".to_owned(),
        ..product()
    };
    committed(&scratch, |work| {
        let key = (news.link.clone(), news.title.clone());
        let diff = diff_products(&[], &[product(), news.clone()]);
        ok(work.products().apply_diff(&diff, t0(), &[key]));
    });
    let announced: BTreeMap<String, bool> = ok(scratch.work().products().tracked())
        .into_iter()
        .map(|t| (t.product.title, t.announced))
        .collect();
    assert_eq!(
        announced,
        BTreeMap::from([(product().title, false), ("EB-05".to_owned(), true)])
    );
}

#[test]
fn test_product_tags_and_changes_go_with_their_product() {
    let scratch = Scratch::new();
    product_diff(&scratch, &[tagged(&["PREMIUM BANDAI"])], t0());
    let priced = Product {
        price: "USD $5.49".to_owned(),
        ..tagged(&["PREMIUM BANDAI"])
    };
    product_diff(&scratch, &[priced], t1());
    ok(scratch
        .raw()
        .execute("DELETE FROM product", [])
        .map_err(crate::errors::failed));
    assert_eq!(scratch.count("SELECT COUNT(*) FROM product_tag"), 0);
    assert_eq!(scratch.count("SELECT COUNT(*) FROM product_change"), 0);
}

#[test]
fn test_tags_that_did_not_change_are_not_written_again() {
    let scratch = Scratch::new();
    let both = tagged(&["PREMIUM BANDAI", "Official Shops Exclusive"]);
    product_diff(&scratch, std::slice::from_ref(&both), t0());
    let sync = |products: &[Product]| {
        let mut work = scratch.work();
        let sent = statements(&mut work, |work| {
            let stored = ok(work.products().stored());
            ok(work
                .products()
                .apply_diff(&diff_products(&stored, products), t1(), &[]));
        });
        ok(work.commit());
        sent
    };
    let tag_writes = |sent: &[String], verbs: &[&str]| {
        sent.iter()
            .filter(|s| s.contains("product_tag") && verbs.iter().any(|verb| s.starts_with(verb)))
            .count()
    };
    let same = sync(std::slice::from_ref(&both));
    assert_eq!(tag_writes(&same, &["delete", "insert"]), 0, "{same:#?}");
    let fewer = tagged(&["PREMIUM BANDAI"]);
    let changed = sync(std::slice::from_ref(&fewer));
    assert!(tag_writes(&changed, &["delete"]) > 0);
    assert_eq!(
        product_diff(&scratch, &[fewer], t1())[0].product.tags,
        vec!["PREMIUM BANDAI"]
    );
}

#[test]
fn unit_a_product_gone_meanwhile_is_missing() {
    let scratch = Scratch::new();
    let diff = Diff {
        matched: vec![Match {
            key: 404,
            value: product(),
            changes: vec![],
            restored: false,
        }],
        ..Diff::default()
    };
    let error = failing(&scratch, |work| {
        work.products().apply_diff(&diff, t0(), &[])
    });
    assert_eq!(error, StoreError::Missing("product 404".to_owned()));
}
