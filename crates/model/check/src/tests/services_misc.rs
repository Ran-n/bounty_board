/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:09.402519
+ Revised: 	2026/12/19 22:51:09.402519
*/

//! Geocoding, notification setup, start at logon and the clock (Python's `tests/application/test_services_misc.py`,
//! first part; its scheduler tests are in `scheduler.rs`).

use super::board::seed;
use super::world::World;
use bounty_board_alerts::{ChatFinder, NotificationSetup, NotifyError};
use bounty_board_core::clock::{Clock, utc_now};
use bounty_board_core::events::Regional;
use bounty_board_core::geo::{Coordinates, Place};
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::stop::StopSignal;
use bounty_board_core::store::{UnitOfWork, UnitOfWorkFactory};
use bounty_board_core::testing::regional;
use bounty_board_settings::ports::{SMTP_PASSWORD, TELEGRAM_TOKEN};
use bounty_board_settings::testing::{FakeAutostart, FakeSettings, FakeVault};
use bounty_board_settings::{Autostart, SettingsRepository, StartAtLogon, Switch};
use bounty_board_stores::{GeocodeError, Venues};
use jiff::Timestamp;
use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Mutex};
use tracing::Level;

fn venue(organizer: &str, venue: &str) -> Regional {
    Regional {
        organizer: organizer.to_owned(),
        venue: venue.to_owned(),
        ..regional()
    }
}

fn elx() -> Coordinates {
    Coordinates::new(38.26, -0.70)
}

// ---------------------------------------------------------------- geocoding

#[test]
fn test_fill_missing_caches_hits_and_misses() {
    let w = World::new();
    seed(&w, &[venue("A", "Elx, Spain"), venue("B", "Nowhere")]);
    w.geocoder.place("Elx, Spain", (38.26, -0.70), "");
    assert_eq!(w.geocoding.missing().unwrap(), ["Elx, Spain", "Nowhere"]);
    assert_eq!(w.geocoding.fill_missing(&StopSignal::new()).unwrap(), 2);
    let known = w.uow.begin().unwrap().venues().known().unwrap();
    let expected = BTreeMap::from([
        ("Elx, Spain".to_owned(), Some(elx())),
        ("Nowhere".to_owned(), None),
    ]);
    assert_eq!(known, expected);
    assert!(w.geocoding.missing().unwrap().is_empty());
}

#[test]
fn test_fill_missing_keeps_the_country_and_asks_again_for_venues_looked_up_before_countries() {
    let w = World::new();
    seed(&w, &[venue("A", "Elx, Spain"), venue("B", "Old, Spain")]);
    let old = Place {
        coordinates: Coordinates::new(1.0, 2.0),
        country: String::new(),
    };
    let mut work = w.uow.begin().unwrap();
    work.venues()
        .put("Old, Spain", Some(&old), w.clock.now())
        .unwrap();
    work.commit().unwrap();
    // a row cached before countries were kept
    w.uow
        .update(|s| s.venues.lookups.values_mut().for_each(|l| l.country = None));
    w.geocoder.place("Elx, Spain", (38.26, -0.70), "ES");
    w.geocoder.place("Old, Spain", (1.0, 2.0), "ES");
    assert_eq!(w.geocoding.missing().unwrap(), ["Elx, Spain", "Old, Spain"]);
    assert_eq!(w.geocoding.fill_missing(&StopSignal::new()).unwrap(), 2);
    let countries = w.uow.begin().unwrap().venues().countries().unwrap();
    let es = Some("ES".to_owned());
    let expected = BTreeMap::from([
        ("Elx, Spain".to_owned(), es.clone()),
        ("Old, Spain".to_owned(), es),
    ]);
    assert_eq!(countries, expected);
    assert!(w.geocoding.missing().unwrap().is_empty());
}

#[test]
fn test_fill_missing_stops_on_service_error_without_caching() {
    let w = World::new();
    seed(&w, &[venue("A", "Elx, Spain")]);
    w.geocoder.fail_with(GeocodeError("429".to_owned()));
    assert_eq!(w.geocoding.fill_missing(&StopSignal::new()).unwrap(), 0);
    assert_eq!(w.geocoding.missing().unwrap(), ["Elx, Spain"]);
}

#[test]
fn test_fill_missing_honours_stop() {
    let w = World::new();
    seed(&w, &[venue("A", "Elx, Spain")]);
    let stop = StopSignal::new();
    stop.set();
    assert_eq!(w.geocoding.fill_missing(&stop).unwrap(), 0);
}

#[test]
fn test_home_set_and_clear() {
    let w = World::new();
    w.geocoder.place("Vigo, Spain", (42.24, -8.72), "");
    assert_eq!(
        w.geocoding.set_home("Vigo, Spain").unwrap(),
        Some(Coordinates::new(42.24, -8.72))
    );
    assert!(w.current().home.label == "Vigo, Spain" && w.current().home.is_set());
    assert_eq!(w.geocoding.set_home("Atlantis").unwrap(), None);
    assert_eq!(w.current().home.label, "Vigo, Spain");
    w.geocoding.clear_home().unwrap();
    assert!(!w.current().home.is_set());
}

#[test]
fn test_home_picked_on_the_map() {
    let w = World::new();
    w.geocoding
        .set_home_at(Coordinates::new(42.24061, -8.72071))
        .unwrap();
    let home = w.current().home.clone();
    assert_eq!(
        (home.latitude, home.longitude),
        (Some(42.24061), Some(-8.72071))
    );
    assert_eq!(home.label, "Map point 42.2406; -8.7207");
    assert!(w.geocoder.asked().is_empty());
}

#[test]
fn regression_the_home_address_never_reaches_the_log() {
    // The typed address was logged, and the log goes into the diagnostics file as it is, while the same file
    // masks the address in the settings.
    let w = World::new();
    w.geocoder
        .place("Rúa do Príncipe 1, Vigo", (42.24, -8.72), "");
    let (_, log) = logs_at(Level::DEBUG, || {
        w.geocoding.set_home("Rúa do Príncipe 1, Vigo").unwrap()
    });
    assert!(log.contains("home location set"), "{log}");
    assert!(!log.contains("Príncipe") && !log.contains("42.24"), "{log}");
}

// ---------------------------------------------------------------- notification setup

/// Finds the given chat, or fails as Telegram would.
struct FakeChatFinder(Result<String, NotifyError>);

impl ChatFinder for FakeChatFinder {
    fn find_chat_id(&self) -> Result<String, NotifyError> {
        self.0.clone()
    }
}

fn setup(
    w: &World,
    vault: Arc<FakeVault>,
    found: Result<String, NotifyError>,
) -> NotificationSetup<super::world::uow::CheckUow> {
    NotificationSetup::new(w.dispatcher.clone(), vault, Arc::new(FakeChatFinder(found)))
}

#[test]
fn test_notification_setup() {
    let w = World::new();
    let vault = Arc::new(FakeVault::default());
    let setup = setup(&w, vault.clone(), Ok("77".to_owned()));
    assert_eq!(setup.smtp_password().unwrap(), "");
    setup.save_smtp_password("pw").unwrap();
    setup.save_telegram_token("tok").unwrap();
    let saved = vault.secrets.lock().unwrap().clone();
    let expected = BTreeMap::from([
        (SMTP_PASSWORD.to_owned(), "pw".to_owned()),
        (TELEGRAM_TOKEN.to_owned(), "tok".to_owned()),
    ]);
    assert_eq!(saved, expected);
    assert_eq!(
        (
            setup.smtp_password().unwrap(),
            setup.telegram_token().unwrap()
        ),
        ("pw".to_owned(), "tok".to_owned())
    );
    assert_eq!(setup.find_telegram_chat().unwrap(), "77");
    assert_eq!(w.current().telegram.chat_id, ""); // the field saves it
    assert!(setup.send_test().unwrap().deliveries[0].ok);
    assert!(
        w.notifier
            .sent()
            .last()
            .unwrap()
            .title
            .ends_with("it works!")
    );
}

#[test]
fn test_a_player_test_goes_through_the_dispatcher() {
    let w = World::new();
    let ana = w.players.add().unwrap();
    let setup = setup(&w, Arc::default(), Ok(String::new()));
    assert!(
        setup
            .send_player_test(ana.id.expect("saved"))
            .unwrap()
            .deliveries
            .is_empty()
    ); // no contact switched on
}

#[test]
fn test_find_chat_none_or_error() {
    let w = World::new();
    assert_eq!(
        setup(&w, Arc::default(), Ok(String::new()))
            .find_telegram_chat()
            .unwrap(),
        ""
    );
    let failing = setup(&w, Arc::default(), Err(NotifyError("x".to_owned())));
    assert_eq!(
        failing.find_telegram_chat(),
        Err(NotifyError("x".to_owned()))
    );
}

// ---------------------------------------------------------------- start at logon

/// The fake start-at-logon entry, with the changes asked of it.
#[derive(Default)]
struct CountedAutostart {
    inner: FakeAutostart,
    calls: Mutex<Vec<&'static str>>,
}

impl CountedAutostart {
    fn enabled(&self) -> bool {
        self.inner.is_enabled().unwrap()
    }

    fn calls(&self) -> Vec<&'static str> {
        self.calls.lock().unwrap().clone()
    }
}

impl Autostart for CountedAutostart {
    fn is_enabled(&self) -> io::Result<bool> {
        self.inner.is_enabled()
    }

    fn enable(&self) -> io::Result<()> {
        self.calls.lock().unwrap().push("enable");
        self.inner.enable()
    }

    fn disable(&self) -> io::Result<()> {
        self.calls.lock().unwrap().push("disable");
        self.inner.disable()
    }
}

#[test]
fn test_start_at_logon_set_and_sync() {
    let settings = Arc::new(FakeSettings::default());
    let auto = Arc::new(CountedAutostart::default());
    let startup = StartAtLogon::new(auto.clone(), settings.clone());
    startup.set(Switch::On).unwrap();
    assert!(auto.enabled() && settings.current().start_at_logon);
    auto.inner.disable().unwrap(); // entry removed or stale
    startup.sync().unwrap();
    assert_eq!(auto.calls().last(), Some(&"enable"));
    startup.set(Switch::Off).unwrap();
    startup.sync().unwrap();
    assert!(!auto.enabled());
    assert_eq!(auto.calls(), ["enable", "enable", "disable"]);
}

#[test]
fn test_sync_removes_a_stale_entry_while_the_setting_is_off() {
    let settings = Arc::new(FakeSettings::default());
    let auto = Arc::new(CountedAutostart::default());
    auto.inner.enable().unwrap();
    StartAtLogon::new(auto.clone(), settings).sync().unwrap();
    assert!(!auto.enabled());
    assert_eq!(auto.calls(), ["disable"]);
}

#[test]
fn test_utc_now_is_the_current_moment_in_utc() {
    let before = Timestamp::now();
    let now = utc_now();
    assert!(before <= now && now <= Timestamp::now());
    // a Timestamp is an instant counted from the UTC epoch, as the computer's clock is
    let system = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    let seconds = i64::try_from(system.as_secs()).unwrap();
    assert!((seconds - now.as_second()).abs() <= 1);
}
