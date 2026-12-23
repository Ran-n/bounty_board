/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:04.805504
+ Revised: 	2026/12/23 15:00:20.463702
*/

//! Use case: locate venues (cached, with their country) and the user's home location.

use crate::TARGET;
use crate::ports::{GeocodeError, Geocoder, TournamentVenues, Venues};
use bounty_board_core::clock::Clock;
use bounty_board_core::geo::Coordinates;
use bounty_board_core::stop::StopSignal;
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use bounty_board_i18n::{decimal, t_with};
use bounty_board_settings::{SettingsLocked, SettingsRepository};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The home could not be set: the geocoder failed, or the settings can't be saved this run.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HomeError {
    #[error(transparent)]
    Geocode(#[from] GeocodeError),
    #[error(transparent)]
    Locked(#[from] SettingsLocked),
}

/// Looks venues and the home up.
pub struct GeocodeVenues<F> {
    uow: Arc<F>,
    geocoder: Arc<dyn Geocoder>,
    settings: Arc<dyn SettingsRepository>,
    clock: Arc<dyn Clock>,
}

impl<F> GeocodeVenues<F>
where
    F: UnitOfWorkFactory,
    F::Work: Venues + TournamentVenues,
{
    pub fn new(
        uow: Arc<F>,
        geocoder: Arc<dyn Geocoder>,
        settings: Arc<dyn SettingsRepository>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            uow,
            geocoder,
            settings,
            clock,
        }
    }

    /// Venues never looked up, plus located ones whose country was never asked for, A to Z.
    pub fn missing(&self) -> Result<Vec<String>, StoreError> {
        let mut work = self.uow.begin()?;
        let known = work.venues().known()?;
        let countries = work.venues().countries()?;
        let venues: BTreeSet<String> = work
            .tournament_venues()?
            .into_iter()
            .filter(|venue| !venue.is_empty())
            .collect();
        work.commit()?;
        let wanted = |venue: &String| match known.get(venue) {
            None => true,
            Some(found) => found.is_some() && countries.get(venue).is_none_or(Option::is_none),
        };
        Ok(venues.into_iter().filter(wanted).collect())
    }

    /// Looks up every venue in [`missing`](Self::missing); returns how many were stored. Stops early when `stop`
    /// is set, and at the first geocoder failure (the service is unreachable: retried on the next check rather
    /// than caching a false miss).
    pub fn fill_missing(&self, stop: &StopSignal) -> Result<usize, StoreError> {
        let mut stored = 0;
        // one venue after another on purpose: Nominatim allows one request a second (the geocoder waits it out)
        for venue in self.missing()? {
            if stop.is_set() {
                tracing::info!(target: TARGET, "venue geocoding interrupted after {stored}");
                break;
            }
            let found = match self.geocoder.locate(&venue) {
                Ok(found) => found,
                Err(error) => {
                    tracing::warn!(target: TARGET, "venue geocoding paused: {error}");
                    break;
                }
            };
            let mut work = self.uow.begin()?;
            work.venues()
                .put(&venue, found.as_ref(), self.clock.now())?;
            work.commit()?;
            stored += 1;
        }
        if stored > 0 {
            tracing::info!(target: TARGET, "geocoded {stored} venue(s)");
        }
        Ok(stored)
    }

    /// Locates `place` and saves it as home; `None` (and nothing saved) when not found.
    pub fn set_home(&self, place: &str) -> Result<Option<Coordinates>, HomeError> {
        let before = self.settings.current().home.clone();
        let Some(found) = self.geocoder.locate(place)? else {
            return Ok(None);
        };
        if self.settings.current().home != before {
            tracing::info!(target: TARGET, "home was set another way meanwhile: the place looked up is not kept");
            return Ok(Some(found.coordinates));
        }
        self.save_home(place, found.coordinates)?;
        tracing::info!(target: TARGET, "home location set"); // never the address: the logs go into diagnostics
        Ok(Some(found.coordinates))
    }

    /// Saves a point picked on the map as home; its label is its coordinates.
    pub fn set_home_at(&self, place: Coordinates) -> Result<(), SettingsLocked> {
        let (lat, lon) = (decimal(place.latitude, 4), decimal(place.longitude, 4));
        let label = t_with("home.map_point", &[("lat", &lat), ("lon", &lon)]);
        self.save_home(&label, place)?;
        tracing::info!(target: TARGET, "home location picked on the map");
        Ok(())
    }

    fn save_home(&self, label: &str, place: Coordinates) -> Result<(), SettingsLocked> {
        self.settings.update(&mut |settings| {
            settings.home.label = label.to_owned();
            settings.home.latitude = Some(place.latitude);
            settings.home.longitude = Some(place.longitude);
        })?;
        Ok(())
    }

    pub fn clear_home(&self) -> Result<(), SettingsLocked> {
        self.settings.update(&mut |settings| {
            settings.home.label = String::new();
            settings.home.latitude = None;
            settings.home.longitude = None;
        })?;
        tracing::info!(target: TARGET, "home location cleared");
        Ok(())
    }
}
