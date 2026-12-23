/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:16.014863
+ Revised: 	2026/12/16 04:46:16.014863
*/

//! The rows of store events: reading one with its store, writing one.

use crate::errors::failed;
use crate::repositories::{change_one, exec};
use crate::time::Utc;
use crate::zones::{zone, zone_name};
use bounty_board_core::geo::Coordinates;
use bounty_board_core::money::Money;
use bounty_board_core::store::StoreError;
use bounty_board_stores::store_events::StoreEvent;
use jiff::Timestamp;
use rusqlite::{Connection, Row, params};

/// The columns [`event`] reads, the first 17 of a query on `store_event` joined with `store`.
pub(super) const EVENT: &str = "store_event.id, store.id, store.name, series, starts_at, timezone, address, \
     latitude, longitude, fee_minor, fee_currency, capacity, lottery, registration_opens_at, cancelled, store.link, \
     listed_at";

/// The event in a row's first columns ([`EVENT`]), its start on the clock it was stored with.
pub(super) fn event(row: &Row<'_>) -> Result<StoreEvent, StoreError> {
    let starts_at: Utc = row.get(4).map_err(failed)?;
    let clock = zone(&row.get::<_, String>(5).map_err(failed)?)?;
    let coordinates = pair::<f64, f64>(row, 7).map_err(failed)?;
    let fee = pair::<i64, String>(row, 9).map_err(failed)?;
    let read = || -> rusqlite::Result<StoreEvent> {
        Ok(StoreEvent {
            id: row.get(0)?,
            store_id: row.get(1)?,
            store_name: row.get(2)?,
            series: row.get(3)?,
            starts_at: starts_at.0.to_zoned_datetime(clock.clone()),
            address: row.get(6)?,
            coordinates: coordinates.map(|(lat, lon)| Coordinates::new(lat, lon)),
            entry_fee: fee.map(|(amount, currency)| Money::new(amount, currency)),
            capacity: row.get(11)?,
            lottery: row.get(12)?,
            registration_opens_at: row.get::<_, Option<Utc>>(13)?.map(|at| at.0),
            cancelled: row.get(14)?,
            store_link: row.get(15)?,
            listed_at: row.get::<_, Option<Utc>>(16)?.map(|at| at.0),
        })
    };
    read().map_err(failed)
}

/// Two columns from `first` on that are set together, or `None` when either is not.
fn pair<A: rusqlite::types::FromSql, B: rusqlite::types::FromSql>(
    row: &Row<'_>,
    first: usize,
) -> rusqlite::Result<Option<(A, B)>> {
    let a: Option<A> = row.get(first)?;
    let b: Option<B> = row.get(first + 1)?;
    Ok(a.zip(b))
}

pub(super) fn add_event(
    connection: &Connection,
    e: &StoreEvent,
    now: Timestamp,
) -> Result<(), StoreError> {
    let (latitude, longitude) = coordinates(e);
    let (fee, currency) = fee(e);
    exec(
        connection,
        "INSERT INTO store_event (id, store_id, series, starts_at, timezone, address, latitude, longitude, \
         fee_minor, fee_currency, capacity, lottery, registration_opens_at, cancelled, listed_at, first_seen, \
         last_seen) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?16)",
        params![
            e.id,
            e.store_id,
            e.series,
            Utc(e.starts_at.timestamp()),
            zone_name(&e.starts_at),
            e.address,
            latitude,
            longitude,
            fee,
            currency,
            e.capacity,
            e.lottery,
            e.registration_opens_at.map(Utc),
            e.cancelled,
            e.listed_at.map(Utc),
            Utc(now)
        ],
    )
}

pub(super) fn update_event(
    connection: &Connection,
    id: i64,
    e: &StoreEvent,
    now: Timestamp,
) -> Result<(), StoreError> {
    let (latitude, longitude) = coordinates(e);
    let (fee, currency) = fee(e);
    change_one(
        connection,
        "UPDATE store_event SET store_id = ?1, series = ?2, starts_at = ?3, timezone = ?4, address = ?5, \
         latitude = ?6, longitude = ?7, fee_minor = ?8, fee_currency = ?9, capacity = ?10, lottery = ?11, \
         registration_opens_at = ?12, cancelled = ?13, listed_at = ?14, last_seen = ?15, removed_at = NULL \
         WHERE id = ?16",
        params![
            e.store_id,
            e.series,
            Utc(e.starts_at.timestamp()),
            zone_name(&e.starts_at),
            e.address,
            latitude,
            longitude,
            fee,
            currency,
            e.capacity,
            e.lottery,
            e.registration_opens_at.map(Utc),
            e.cancelled,
            e.listed_at.map(Utc),
            Utc(now),
            id
        ],
        || format!("store event {id}"),
    )
}

fn coordinates(e: &StoreEvent) -> (Option<f64>, Option<f64>) {
    let place = e.coordinates;
    (place.map(|p| p.latitude), place.map(|p| p.longitude))
}

fn fee(e: &StoreEvent) -> (Option<i64>, Option<&str>) {
    let fee = e.entry_fee.as_ref();
    (
        fee.map(|f| f.amount_minor),
        fee.map(|f| f.currency.as_str()),
    )
}
