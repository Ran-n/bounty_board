/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:15.797170
+ Revised: 	2026/12/16 04:46:15.797170
*/

//! Prize tables and prize pictures per tournament page (Python's `SqlPrizeStore`).

use super::{exec, rows};
use crate::Work;
use bounty_board_core::store::StoreError;
use bounty_board_events::ports::PrizeStore;
use bounty_board_events::prizes::{PrizeGallery, PrizePicture, PrizeTable, PrizeTier};
use rusqlite::{Connection, params};
use std::collections::BTreeMap;

/// Each page's entries in order, each with its lines in order: tiers and their items, or pictures and their images.
type Grouped = BTreeMap<String, Vec<(String, Vec<String>)>>;

impl PrizeStore for Work {
    fn all(&mut self) -> Result<BTreeMap<String, PrizeTable>, StoreError> {
        let grouped = grouped(
            self.reading(),
            "SELECT page_url, position, label FROM prize_tier ORDER BY page_url, position",
            "SELECT page_url, tier_position, text FROM prize_item ORDER BY page_url, tier_position, position",
        );
        let grouped = grouped?;
        Ok(grouped
            .into_iter()
            .map(|(url, tiers)| {
                let table = tiers
                    .into_iter()
                    .map(|(label, items)| PrizeTier { label, items });
                (url, table.collect())
            })
            .collect())
    }

    fn replace(&mut self, page_url: &str, table: &[PrizeTier]) -> Result<(), StoreError> {
        let connection = self.writing()?;
        clear(connection, page_url, ["prize_item", "prize_tier"])?;
        let entries = table.iter().map(|tier| (&tier.label, &tier.items));
        put(connection, page_url, entries, &PRIZE_ROWS)
    }

    fn pictures(&mut self) -> Result<BTreeMap<String, PrizeGallery>, StoreError> {
        let grouped = grouped(
            self.reading(),
            "SELECT page_url, position, caption FROM prize_picture ORDER BY page_url, position",
            "SELECT page_url, picture_position, url FROM prize_picture_image \
             ORDER BY page_url, picture_position, position",
        );
        let grouped = grouped?;
        Ok(grouped
            .into_iter()
            .map(|(url, pictures)| {
                let gallery = pictures
                    .into_iter()
                    .map(|(caption, urls)| PrizePicture { caption, urls });
                (url, gallery.collect())
            })
            .collect())
    }

    fn replace_pictures(
        &mut self,
        page_url: &str,
        gallery: &[PrizePicture],
    ) -> Result<(), StoreError> {
        let connection = self.writing()?;
        let tables = ["prize_picture_image", "prize_picture"];
        clear(connection, page_url, tables)?;
        let entries = gallery
            .iter()
            .map(|picture| (&picture.caption, &picture.urls));
        put(connection, page_url, entries, &PICTURE_ROWS)
    }
}

/// The two inserts of one kind of entry: the entry (page, position, label) and its lines (page, entry, position,
/// text).
struct Inserts {
    entry: &'static str,
    line: &'static str,
}

const PRIZE_ROWS: Inserts = Inserts {
    entry: "INSERT INTO prize_tier (page_url, position, label) VALUES (?1, ?2, ?3)",
    line: "INSERT INTO prize_item (page_url, tier_position, position, text) VALUES (?1, ?2, ?3, ?4)",
};

const PICTURE_ROWS: Inserts = Inserts {
    entry: "INSERT INTO prize_picture (page_url, position, caption) VALUES (?1, ?2, ?3)",
    line: "INSERT INTO prize_picture_image (page_url, picture_position, position, url) VALUES (?1, ?2, ?3, ?4)",
};

/// Deletes the page's rows from `tables`, in that order.
fn clear(connection: &Connection, page_url: &str, tables: [&str; 2]) -> Result<(), StoreError> {
    tables.iter().try_for_each(|table| {
        let sql = format!("DELETE FROM {table} WHERE page_url = ?1");
        exec(connection, &sql, [page_url])
    })
}

/// Stores a page's entries, numbered from 0 in the order given, every entry before any line.
fn put<'a>(
    connection: &Connection,
    page_url: &str,
    entries: impl Iterator<Item = (&'a String, &'a Vec<String>)> + Clone,
    inserts: &Inserts,
) -> Result<(), StoreError> {
    for (position, (label, _)) in (0_i64..).zip(entries.clone()) {
        let values = params![page_url, position, label];
        exec(connection, inserts.entry, values)?;
    }
    for (position, (_, lines)) in (0_i64..).zip(entries) {
        for (index, line) in (0_i64..).zip(lines) {
            let values = params![page_url, position, index, line];
            exec(connection, inserts.line, values)?;
        }
    }
    Ok(())
}

/// The entries `entries_sql` selects (page, position, label), each with the lines `lines_sql` selects for it
/// (page, entry position, text), by page.
fn grouped(
    connection: &Connection,
    entries_sql: &str,
    lines_sql: &str,
) -> Result<Grouped, StoreError> {
    let mut lines: BTreeMap<(String, i64), Vec<String>> = BTreeMap::new();
    for (url, position, text) in rows(connection, lines_sql, [], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, String>(2)?,
        ))
    })? {
        lines.entry((url, position)).or_default().push(text);
    }
    let mut grouped = Grouped::new();
    for (url, position, label) in rows(connection, entries_sql, [], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, String>(2)?,
        ))
    })? {
        let found = lines.remove(&(url.clone(), position)).unwrap_or_default();
        grouped.entry(url).or_default().push((label, found));
    }
    Ok(grouped)
}
