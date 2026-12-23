/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:15.505493
+ Revised: 	2026/12/16 04:46:17.762136
*/

//! The rows of event pages and tournaments: reading them, writing them.

use crate::repositories::{change_one, exec};
use crate::time::Utc;
use bounty_board_core::events::{EventPage, Regional};
use bounty_board_core::store::StoreError;
use jiff::Timestamp;
use rusqlite::{Connection, Row, params};

pub(super) fn add_regional(
    connection: &Connection,
    r: &Regional,
    now: Timestamp,
) -> Result<(), StoreError> {
    exec(
        connection,
        "INSERT INTO regional (page_url, region, organizer, date_text, venue, link, registration_note, \
         first_seen, last_seen) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
        params![
            r.page_url,
            r.region,
            r.organizer,
            r.date_text,
            r.venue,
            r.link,
            r.registration_note,
            Utc(now)
        ],
    )
}

pub(super) fn update_regional(
    connection: &Connection,
    id: i64,
    r: &Regional,
    now: Timestamp,
) -> Result<(), StoreError> {
    change_one(
        connection,
        "UPDATE regional SET page_url = ?1, region = ?2, organizer = ?3, date_text = ?4, venue = ?5, link = ?6, \
         registration_note = ?7, last_seen = ?8, removed_at = NULL WHERE id = ?9",
        params![
            r.page_url,
            r.region,
            r.organizer,
            r.date_text,
            r.venue,
            r.link,
            r.registration_note,
            Utc(now),
            id
        ],
        || format!("tournament {id}"),
    )
}

/// The page in a row's first four columns.
pub(super) fn page(row: &Row<'_>) -> rusqlite::Result<EventPage> {
    Ok(EventPage {
        url: row.get(0)?,
        title: row.get(1)?,
        kind: row.get(2)?,
        period: row.get(3)?,
    })
}

/// The tournament in a row's columns 1 to 7 (column 0 is its ID).
pub(super) fn regional(row: &Row<'_>) -> rusqlite::Result<Regional> {
    Ok(Regional {
        page_url: row.get(1)?,
        region: row.get(2)?,
        organizer: row.get(3)?,
        date_text: row.get(4)?,
        venue: row.get(5)?,
        link: row.get(6)?,
        registration_note: row.get(7)?,
    })
}
