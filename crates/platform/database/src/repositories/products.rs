/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:15.848962
+ Revised: 	2026/12/23 15:00:21.480299
*/

//! The official product list, its shop tags and change history (Python's `SqlProductStore`).

use super::{DatedChange, History, change_one, dated_changes, exec, latest, pairs, rows, run};
use crate::Work;
use crate::time::{Day, Utc};
use bounty_board_core::diff::Diff;
use bounty_board_core::store::StoreError;
use bounty_board_products::ports::ProductStore;
use bounty_board_products::products::{Product, StoredProduct, TrackedProduct};
use jiff::Timestamp;
use rusqlite::{Connection, Row, params};
use std::collections::BTreeMap;

const PRODUCT: &str = "product.id, link, title, category, release_date, price, image";
const ADD_CHANGE: &str = "INSERT INTO product_change (product_id, field, old_value, new_value, detected_at) \
     VALUES (?1, ?2, ?3, ?4, ?5)";

impl ProductStore for Work {
    fn stored(&mut self) -> Result<Vec<StoredProduct>, StoreError> {
        let connection = self.reading();
        let mut tags = tags(connection)?;
        let sql = format!("SELECT {PRODUCT} FROM product ORDER BY id");
        rows(connection, &sql, [], |row| {
            let id: i64 = row.get(0)?;
            Ok(StoredProduct {
                id,
                product: product(row, tags.remove(&id).unwrap_or_default())?,
            })
        })
    }

    fn apply_diff(
        &mut self,
        diff: &Diff<i64, Product>,
        now: Timestamp,
        announced: &[(String, String)],
    ) -> Result<(), StoreError> {
        let connection = self.writing()?;
        // Read while the PC's clock was ahead: left there, the read before this one would stay in the future.
        exec(
            connection,
            "UPDATE product SET last_seen = ?1 WHERE last_seen > ?1",
            params![Utc(now)],
        )?;
        for product in &diff.added {
            add(connection, product, announced, now)?;
        }
        let stored_tags = if diff.matched.is_empty() {
            BTreeMap::new()
        } else {
            tags(connection)?
        };
        for found in &diff.matched {
            update(connection, found.key, &found.value, now)?;
            let wanted = unique(&found.value.tags);
            if stored_tags.get(&found.key).map_or(&[][..], Vec::as_slice) != wanted.as_slice() {
                // Most products keep theirs: only a change is written.
                let sql = "DELETE FROM product_tag WHERE product_id = ?1";
                exec(connection, sql, [found.key])?;
                put_tags(connection, found.key, &wanted)?;
            }
            History {
                sql: ADD_CHANGE,
                owner: &found.key,
            }
            .add(connection, &found.changes, now)?;
        }
        Ok(())
    }

    fn tracked(&mut self) -> Result<Vec<TrackedProduct>, StoreError> {
        let connection = self.reading();
        let mut tags = tags(connection)?;
        let sql = format!(
            "SELECT {PRODUCT}, first_seen, changed.at, announced FROM product LEFT OUTER JOIN \
             (SELECT product_id, max(detected_at) AS at FROM product_change GROUP BY product_id) AS changed \
             ON changed.product_id = product.id ORDER BY product.id"
        );
        rows(connection, &sql, [], |row| {
            let id: i64 = row.get(0)?;
            Ok(TrackedProduct {
                id,
                product: product(row, tags.remove(&id).unwrap_or_default())?,
                first_seen: row.get::<_, Utc>(7)?.0,
                last_changed_at: row.get::<_, Option<Utc>>(8)?.map(|at| at.0),
                announced: row.get(9)?,
            })
        })
    }

    fn last_read(&mut self) -> Result<Option<Timestamp>, StoreError> {
        latest(self.reading(), "SELECT max(last_seen) FROM product", [])
    }

    fn last_change(
        &mut self,
        product_id: i64,
        field: &str,
    ) -> Result<Option<Timestamp>, StoreError> {
        latest(
            self.reading(),
            "SELECT max(detected_at) FROM product_change WHERE product_id = ?1 AND field = ?2",
            params![product_id, field],
        )
    }

    fn changes(&mut self, product_id: i64) -> Result<Vec<DatedChange>, StoreError> {
        dated_changes(
            self.reading(),
            "SELECT detected_at, field, old_value, new_value FROM product_change WHERE product_id = ?1 \
             ORDER BY detected_at DESC, id DESC",
            product_id,
        )
    }
}

/// Stores a product read for the first time; it was news when `announced` holds its key.
fn add(
    connection: &Connection,
    p: &Product,
    announced: &[(String, String)],
    now: Timestamp,
) -> Result<(), StoreError> {
    let news = announced
        .iter()
        .any(|(link, title)| (link.as_str(), title.as_str()) == p.key());
    run(
        connection,
        "INSERT INTO product (link, title, category, release_date, price, image, announced, first_seen, last_seen) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
        params![
            p.link,
            p.title,
            p.category,
            p.release_date.map(Day),
            p.price,
            p.image,
            news,
            Utc(now)
        ],
    )?;
    put_tags(connection, connection.last_insert_rowid(), &unique(&p.tags))
}

fn update(connection: &Connection, id: i64, p: &Product, now: Timestamp) -> Result<(), StoreError> {
    change_one(
        connection,
        "UPDATE product SET link = ?1, title = ?2, category = ?3, release_date = ?4, price = ?5, image = ?6, \
         last_seen = ?7 WHERE id = ?8",
        params![
            p.link,
            p.title,
            p.category,
            p.release_date.map(Day),
            p.price,
            p.image,
            Utc(now),
            id
        ],
        || format!("product {id}"),
    )
}

/// Every product's tags in the site's order, by product ID.
fn tags(connection: &Connection) -> Result<BTreeMap<i64, Vec<String>>, StoreError> {
    let sql = "SELECT product_id, tag FROM product_tag ORDER BY product_id, position";
    let found: Vec<(i64, String)> = pairs(connection, sql, [])?;
    let mut by_product: BTreeMap<i64, Vec<String>> = BTreeMap::new();
    for (id, tag) in found {
        by_product.entry(id).or_default().push(tag);
    }
    Ok(by_product)
}

fn put_tags(connection: &Connection, product_id: i64, tags: &[String]) -> Result<(), StoreError> {
    let sql = "INSERT INTO product_tag (product_id, position, tag) VALUES (?1, ?2, ?3)";
    (0_i64..)
        .zip(tags)
        .try_for_each(|(position, tag)| exec(connection, sql, params![product_id, position, tag]))
}

/// The tags as stored: each once, in the order first met.
fn unique(tags: &[String]) -> Vec<String> {
    let mut seen = Vec::with_capacity(tags.len());
    for tag in tags {
        if !seen.contains(tag) {
            seen.push(tag.clone());
        }
    }
    seen
}

/// The product in a row's columns 1 to 6 (column 0 is its ID), with its tags.
fn product(row: &Row<'_>, tags: Vec<String>) -> rusqlite::Result<Product> {
    Ok(Product {
        link: row.get(1)?,
        title: row.get(2)?,
        category: row.get(3)?,
        release_date: row.get::<_, Option<Day>>(4)?.map(|day| day.0),
        price: row.get(5)?,
        image: row.get(6)?,
        tags,
        listed_on: None,
    })
}
