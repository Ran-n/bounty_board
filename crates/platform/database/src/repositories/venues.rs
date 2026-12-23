/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:16.125659
+ Revised: 	2026/12/16 04:46:16.125659
*/

//! The geocoding cache: venue text to coordinates and country, or a remembered "not found" (Python's
//! `SqlVenueCache`).

use super::{exec, rows};
use crate::Work;
use crate::time::Utc;
use bounty_board_core::geo::{Coordinates, Place};
use bounty_board_core::store::StoreError;
use bounty_board_stores::ports::VenueCache;
use jiff::Timestamp;
use rusqlite::params;
use std::collections::BTreeMap;

impl VenueCache for Work {
    fn known(&mut self) -> Result<BTreeMap<String, Option<Coordinates>>, StoreError> {
        let found = rows(
            self.reading(),
            "SELECT query, latitude, longitude FROM venue_location",
            [],
            |row| {
                let latitude: Option<f64> = row.get(1)?;
                let longitude: Option<f64> = row.get(2)?;
                let place = latitude
                    .zip(longitude)
                    .map(|(lat, lon)| Coordinates::new(lat, lon));
                Ok((row.get::<_, String>(0)?, place))
            },
        );
        let found = found?;
        Ok(found.into_iter().collect())
    }

    fn countries(&mut self) -> Result<BTreeMap<String, Option<String>>, StoreError> {
        let found = rows(
            self.reading(),
            "SELECT query, country FROM venue_location",
            [],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)),
        );
        let found = found?;
        Ok(found.into_iter().collect())
    }

    fn put(
        &mut self,
        query: &str,
        place: Option<&Place>,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let latitude = place.map(|p| p.coordinates.latitude);
        let longitude = place.map(|p| p.coordinates.longitude);
        let country = place.map_or("", |p| p.country.as_str());
        exec(
            self.writing()?,
            "INSERT INTO venue_location (query, latitude, longitude, looked_up_at, country) \
             VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (query) DO UPDATE SET latitude = excluded.latitude, \
             longitude = excluded.longitude, looked_up_at = excluded.looked_up_at, country = excluded.country",
            params![query, latitude, longitude, Utc(now), country],
        )
    }
}
