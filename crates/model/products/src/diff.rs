/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:38.147551
+ Revised: 	2026/12/15 15:19:38.147551
*/

//! What a read of the product list changed: products by link and title, renames on a link of their own.

use crate::products::{Product, StoredProduct, product_changes};
use bounty_board_core::diff::{Diff, Match};
use std::collections::{HashMap, HashSet};

/// Compares by link and title; then a leftover that is alone on its link on both sides is a rename.
///
/// Repeats of a product in `fetched` (the paged list can show one twice) count once. Nothing is ever `removed`
/// (see the crate's notes on the list).
pub fn diff_products(stored: &[StoredProduct], fetched: &[Product]) -> Diff<i64, Product> {
    let by_key: HashMap<(&str, &str), &StoredProduct> =
        stored.iter().map(|s| (s.product.key(), s)).collect();
    let mut result = Diff::default();
    let mut seen: HashSet<(&str, &str)> = HashSet::new();
    let mut leftovers: Vec<&Product> = Vec::new();
    for product in fetched {
        if !seen.insert(product.key()) {
            continue;
        }
        match by_key.get(&product.key()) {
            Some(old) => result.matched.push(matched(old, product)),
            None => leftovers.push(product),
        }
    }
    let mut fetched_on_link: HashMap<&str, usize> = HashMap::new();
    for (link, _) in &seen {
        *fetched_on_link.entry(link).or_default() += 1;
    }
    for product in leftovers {
        let olds: Vec<&StoredProduct> = stored
            .iter()
            .filter(|s| s.product.link == product.link)
            .collect();
        match olds.as_slice() {
            [old] if fetched_on_link.get(product.link.as_str()) == Some(&1) => {
                result.matched.push(matched(old, product));
            }
            _ => result.added.push(product.clone()),
        }
    }
    result
}

fn matched(old: &StoredProduct, product: &Product) -> Match<i64, Product> {
    Match {
        key: old.id,
        value: product.clone(),
        changes: product_changes(&old.product, product),
        restored: false,
    }
}
