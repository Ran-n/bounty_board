/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:05.512843
+ Revised: 	2026/12/15 15:07:05.512843
*/

//! The venue geocoding and the home location (`application/geocode_venues.py`, whose Python tests run through the
//! wired world in `tests/application/test_services_misc.py`, ported by C2): which venues are looked up, what is
//! cached, when it stops, and the home saved in the settings.

use crate::geocode_venues::{GeocodeVenues, HomeError};
use crate::ports::{GeocodeError, TournamentVenues, VenueCache, Venues};
use crate::testing::FakeGeocoder;
use crate::testing::memory::{Lookup, MemoryVenues};
use bounty_board_core::geo::{Coordinates, Place};
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::stop::StopSignal;
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use bounty_board_core::testing::{FakeClock, start};
use bounty_board_settings::repository::LoadProblem;
use bounty_board_settings::testing::FakeSettings;
use bounty_board_settings::{SettingsLocked, SettingsRepository};
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Debug, Clone, Default)]
struct State {
    venues: MemoryVenues,
    tournaments: Vec<String>,
}

/// The venues and the tournaments' venues in memory, each work a copy that a commit writes back.
#[derive(Default)]
struct World {
    state: Arc<Mutex<State>>,
    failing: Mutex<Option<StoreError>>,
}

struct Work {
    shared: Arc<Mutex<State>>,
    state: State,
}

impl UnitOfWorkFactory for World {
    type Work = Work;

    fn begin(&self) -> Result<Work, StoreError> {
        if let Some(error) = self
            .failing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
        {
            return Err(error);
        }
        let state = self
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        Ok(Work {
            shared: Arc::clone(&self.state),
            state,
        })
    }
}

impl UnitOfWork for Work {
    fn commit(self) -> Result<(), StoreError> {
        *self.shared.lock().unwrap_or_else(PoisonError::into_inner) = self.state;
        Ok(())
    }
}

impl Venues for Work {
    fn venues(&mut self) -> &mut dyn VenueCache {
        &mut self.state.venues
    }
}

impl TournamentVenues for Work {
    fn tournament_venues(&mut self) -> Result<Vec<String>, StoreError> {
        Ok(self.state.tournaments.clone())
    }
}

struct Fixture {
    world: Arc<World>,
    geocoder: Arc<FakeGeocoder>,
    settings: Arc<FakeSettings>,
    geocoding: GeocodeVenues<World>,
}

fn fixture(tournaments: &[&str]) -> Fixture {
    let world = Arc::new(World::default());
    world.state.lock().expect("state").tournaments =
        tournaments.iter().map(|v| (*v).to_owned()).collect();
    let geocoder = Arc::new(FakeGeocoder::default());
    let settings = Arc::new(FakeSettings::default());
    let clock = Arc::new(FakeClock::new(start()));
    let geocoding = GeocodeVenues::new(world.clone(), geocoder.clone(), settings.clone(), clock);
    Fixture {
        world,
        geocoder,
        settings,
        geocoding,
    }
}

impl Fixture {
    fn lookups(&self) -> MemoryVenues {
        self.world.state.lock().expect("state").venues.clone()
    }

    fn cache(&self, venue: &str, place: Option<Place>, country: Option<&str>) {
        let lookup = Lookup {
            coordinates: place.map(|p| p.coordinates),
            country: country.map(str::to_owned),
            looked_up_at: start(),
        };
        let mut state = self.world.state.lock().expect("state");
        state.venues.lookups.insert(venue.to_owned(), lookup);
    }
}

fn place(latitude: f64, longitude: f64, country: &str) -> Place {
    Place {
        coordinates: Coordinates::new(latitude, longitude),
        country: country.to_owned(),
    }
}

#[test]
fn unit_fill_missing_caches_hits_and_misses_once_each() {
    let f = fixture(&["Nowhere", "Elx, Spain", "", "Elx, Spain"]);
    f.geocoder.place("Elx, Spain", (38.26, -0.70), "ES");
    assert_eq!(
        f.geocoding.missing().expect("venues"),
        ["Elx, Spain", "Nowhere"]
    );
    let (stored, logs) = logs_at(tracing::Level::INFO, || {
        f.geocoding.fill_missing(&StopSignal::new())
    });
    assert_eq!(stored.expect("stored"), 2);
    assert!(
        logs.contains("bounty_board::stores: geocoded 2 venue(s)"),
        "{logs}"
    );
    let mut venues = f.lookups();
    let known = venues.known().expect("known");
    assert_eq!(known["Elx, Spain"], Some(Coordinates::new(38.26, -0.70)));
    assert_eq!(known["Nowhere"], None);
    let countries = venues.countries().expect("countries");
    assert_eq!(countries["Elx, Spain"].as_deref(), Some("ES"));
    assert_eq!(countries["Nowhere"].as_deref(), Some(""));
    assert!(f.geocoding.missing().expect("venues").is_empty());
}

#[test]
fn unit_located_venues_without_a_country_are_asked_again_misses_are_not() {
    let f = fixture(&["Old, Spain", "Lost", "Done"]);
    f.cache("Old, Spain", Some(place(1.0, 2.0, "")), None);
    f.cache("Lost", None, None);
    f.cache("Done", Some(place(1.0, 2.0, "ES")), Some("ES"));
    assert_eq!(f.geocoding.missing().expect("venues"), ["Old, Spain"]);
}

#[test]
fn unit_fill_missing_stops_on_a_geocoder_failure_without_caching() {
    let f = fixture(&["Elx, Spain"]);
    f.geocoder
        .fail_with(GeocodeError("HTTP 429 Too Many Requests".to_owned()));
    let (stored, logs) = logs_at(tracing::Level::WARN, || {
        f.geocoding.fill_missing(&StopSignal::new())
    });
    assert_eq!(stored.expect("nothing stored"), 0);
    assert!(
        logs.contains("venue geocoding paused: HTTP 429 Too Many Requests"),
        "{logs}"
    );
    assert_eq!(f.geocoding.missing().expect("venues"), ["Elx, Spain"]);
}

#[test]
fn unit_fill_missing_honours_stop() {
    let f = fixture(&["Elx, Spain"]);
    let stop = StopSignal::new();
    stop.set();
    let (stored, logs) = logs_at(tracing::Level::INFO, || f.geocoding.fill_missing(&stop));
    assert_eq!(stored.expect("nothing stored"), 0);
    assert!(f.geocoder.asked().is_empty());
    assert!(
        logs.contains("venue geocoding interrupted after 0"),
        "{logs}"
    );
}

#[test]
fn unit_a_failing_store_is_reported_not_swallowed() {
    let f = fixture(&["Elx, Spain"]);
    *f.world.failing.lock().expect("failing") = Some(StoreError::Failed("locked".to_owned()));
    assert_eq!(
        f.geocoding.missing(),
        Err(StoreError::Failed("locked".to_owned()))
    );
    assert!(f.geocoding.fill_missing(&StopSignal::new()).is_err());
}

#[test]
fn unit_home_set_and_cleared() {
    let f = fixture(&[]);
    f.geocoder.place("Vigo, Spain", (42.24, -8.72), "ES");
    let (found, logs) = logs_at(tracing::Level::INFO, || f.geocoding.set_home("Vigo, Spain"));
    assert_eq!(found, Ok(Some(Coordinates::new(42.24, -8.72))));
    assert!(
        logs.contains("home location set") && !logs.contains("Vigo"),
        "{logs}"
    );
    let home = f.settings.current().home.clone();
    assert!(home.label == "Vigo, Spain" && home.is_set());
    assert_eq!(f.geocoding.set_home("Atlantis"), Ok(None));
    assert_eq!(f.settings.current().home.label, "Vigo, Spain");
    f.geocoding.clear_home().expect("cleared");
    assert!(!f.settings.current().home.is_set());
    assert_eq!(f.settings.current().home.label, "");
}

#[test]
fn unit_home_picked_on_the_map_is_labelled_with_its_coordinates() {
    let f = fixture(&[]);
    f.geocoding
        .set_home_at(Coordinates::new(42.24061, -8.72071))
        .expect("saved");
    let home = f.settings.current().home.clone();
    assert_eq!(
        (home.latitude, home.longitude),
        (Some(42.24061), Some(-8.72071))
    );
    assert_eq!(home.label, "Map point 42.2406; -8.7207");
    assert!(f.geocoder.asked().is_empty());
}

#[test]
fn unit_home_errors_are_the_geocoders_or_the_locked_settings() {
    let f = fixture(&[]);
    f.geocoder.fail_with(GeocodeError("down".to_owned()));
    let failed = f.geocoding.set_home("Vigo, Spain");
    assert_eq!(
        failed,
        Err(HomeError::Geocode(GeocodeError("down".to_owned())))
    );
    *f.settings.problem.lock().expect("problem") = Some(LoadProblem::Locked);
    *f.geocoder.error.lock().expect("error") = None;
    f.geocoder.place("Vigo, Spain", (42.24, -8.72), "ES");
    assert_eq!(
        f.geocoding.set_home("Vigo, Spain"),
        Err(HomeError::Locked(SettingsLocked))
    );
    assert_eq!(
        f.geocoding.set_home_at(Coordinates::new(1.0, 2.0)),
        Err(SettingsLocked)
    );
    assert_eq!(f.geocoding.clear_home(), Err(SettingsLocked));
    assert_eq!(failed.expect_err("failed").to_string(), "down");
}
