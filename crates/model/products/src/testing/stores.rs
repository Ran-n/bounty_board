/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:45.244506
+ Revised: 	2026/12/15 15:19:45.244506
*/

//! The product and ticket price stores in memory, kept as the database keeps them: products in the order first
//! stored with their tags each once, changes with the moment they were detected, one price per tournament.

use crate::ports::{ProductStore, TicketPriceStore};
use crate::products::{Product, StoredProduct, TrackedProduct};
use bounty_board_core::diff::{Diff, Match};
use bounty_board_core::events::FieldChange;
use bounty_board_core::money::TicketPrice;
use bounty_board_core::store::StoreError;
use bounty_board_events::ports::DatedChange;
use jiff::Timestamp;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProductRow {
    product: Product,
    first_seen: Timestamp,
    last_seen: Timestamp,
    announced: bool,
}

/// The products read so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryProductStore {
    rows: BTreeMap<i64, ProductRow>,
    changes: Vec<(i64, Timestamp, FieldChange)>,
}

/// The product as stored: no listing day, each tag once in the order first met.
fn as_stored(product: &Product) -> Product {
    let mut tags: Vec<String> = Vec::new();
    for tag in &product.tags {
        if !tags.contains(tag) {
            tags.push(tag.clone());
        }
    }
    Product {
        tags,
        listed_on: None,
        ..product.clone()
    }
}

impl MemoryProductStore {
    fn add(&mut self, product: &Product, now: Timestamp, announced: &[(String, String)]) {
        let announced = announced
            .iter()
            .any(|(link, title)| (link.as_str(), title.as_str()) == product.key());
        let id = self.rows.keys().next_back().map_or(1, |last| last + 1);
        let row = ProductRow {
            product: as_stored(product),
            first_seen: now,
            last_seen: now,
            announced,
        };
        self.rows.insert(id, row);
    }

    fn update(&mut self, found: &Match<i64, Product>, now: Timestamp) -> Result<(), StoreError> {
        let row = self
            .rows
            .get_mut(&found.key)
            .ok_or_else(|| StoreError::Missing(format!("product {}", found.key)))?;
        row.product = as_stored(&found.value);
        row.last_seen = now;
        let dated = found
            .changes
            .iter()
            .map(|change| (found.key, now, change.clone()));
        self.changes.extend(dated);
        Ok(())
    }
}

impl ProductStore for MemoryProductStore {
    fn stored(&mut self) -> Result<Vec<StoredProduct>, StoreError> {
        Ok(self
            .rows
            .iter()
            .map(|(id, row)| StoredProduct {
                id: *id,
                product: row.product.clone(),
            })
            .collect())
    }

    fn apply_diff(
        &mut self,
        diff: &Diff<i64, Product>,
        now: Timestamp,
        announced: &[(String, String)],
    ) -> Result<(), StoreError> {
        for product in &diff.added {
            self.add(product, now, announced);
        }
        for found in &diff.matched {
            self.update(found, now)?;
        }
        Ok(())
    }

    fn tracked(&mut self) -> Result<Vec<TrackedProduct>, StoreError> {
        Ok(self
            .rows
            .iter()
            .map(|(id, row)| TrackedProduct {
                id: *id,
                product: row.product.clone(),
                first_seen: row.first_seen,
                last_changed_at: self.latest(*id, None),
                announced: row.announced,
            })
            .collect())
    }

    fn last_read(&mut self) -> Result<Option<Timestamp>, StoreError> {
        Ok(self.rows.values().map(|row| row.last_seen).max())
    }

    fn last_change(
        &mut self,
        product_id: i64,
        field: &str,
    ) -> Result<Option<Timestamp>, StoreError> {
        Ok(self.latest(product_id, Some(field)))
    }

    fn changes(&mut self, product_id: i64) -> Result<Vec<DatedChange>, StoreError> {
        let mut found: Vec<DatedChange> = self
            .changes
            .iter()
            .filter(|(id, _, _)| *id == product_id)
            .map(|(_, at, change)| (*at, change.clone()))
            .rev()
            .collect();
        found.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        Ok(found)
    }
}

impl MemoryProductStore {
    /// When a product last changed, in `field` only when given.
    fn latest(&self, product_id: i64, field: Option<&str>) -> Option<Timestamp> {
        self.changes
            .iter()
            .filter(|(id, _, change)| *id == product_id && field.is_none_or(|f| change.field == f))
            .map(|(_, at, _)| *at)
            .max()
    }
}

/// One price per tournament.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryTicketPriceStore {
    pub prices: BTreeMap<i64, TicketPrice>,
}

impl TicketPriceStore for MemoryTicketPriceStore {
    fn all(&mut self) -> Result<BTreeMap<i64, TicketPrice>, StoreError> {
        Ok(self.prices.clone())
    }

    fn put(&mut self, regional_id: i64, price: &TicketPrice) -> Result<(), StoreError> {
        self.prices.insert(regional_id, price.clone());
        Ok(())
    }
}
