/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:27:22.336446
+ Revised: 	2026/12/22 02:00:43.718477
*/

//! The made-up world: everything outside the folder is answered by a stand-in that writes down what it was asked,
//! and every tab has something to show.

use super::{
    Demo, Twist, accounts, data, open,
    outside::{self, Outside},
    pc,
};
use crate::{
    composition::{Adapters, Services},
    one_language::Scratch,
    paths::DataFolder,
};
use bounty_board_alerts::Message;
use bounty_board_licence::testing::{KEY, LicenceWorld};
use bounty_board_map::{Shade, TileKey, TileLayer};
use bounty_board_settings::{Settings, Switch, ports::tcg_plus_token};
use bounty_board_stores::{StoreSearch, testing::NEAR};
use jiff::civil::date;
use std::{
    collections::BTreeSet,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

mod twists;

/// A scratch folder for the demo, the language held while it lasts: the demo follows its settings' language.
fn folder() -> (Scratch, DataFolder) {
    let scratch = Scratch::make();
    let folder = DataFolder::at(scratch.path().join("home")).expect("created");
    (scratch, folder)
}

fn opened(twists: &[Twist]) -> (Scratch, DataFolder, Services) {
    let (scratch, folder) = folder();
    let services = open(&folder, twists).expect("the demo opens");
    (scratch, folder, services)
}

/// The app's use cases let go of their files, so the folder can be deleted.
fn close(services: Services) {
    services.scheduler.stop(Duration::from_secs(5));
    services.settings.close();
    drop(services);
}

#[test]
fn unit_every_tab_has_something_to_show() {
    let (_scratch, _, services) = opened(&[]);
    let tournaments = services.board.regionals().expect("tournaments");
    let named = |name: &str| tournaments.iter().find(|t| t.regional.organizer == name);
    assert_eq!(tournaments.len(), 4);
    let bordeaux = named("Bordeaux Open").expect("Bordeaux");
    assert_eq!(bordeaux.regional.date_text, "November 14-15, 2026");
    assert_eq!(
        services.board.changes(bordeaux.id).expect("history").len(),
        1
    );
    let events = services.board.store_events(None).expect("store events");
    assert_eq!(events.len(), 4);
    assert_eq!(services.products.listing().expect("products").len(), 3);
    assert_eq!(services.players.all().expect("players").len(), 2);
    assert!(services.board.unread_count().expect("alerts") > 0);
    let run = services
        .board
        .last_run()
        .expect("the log")
        .expect("a check");
    assert!(run.outcome.expect("finished").ok);
    assert_eq!(services.scheduler.last_error(), "");
    assert!(services.licence.status().licensed());
    let signed_in = services.entries.accounts().expect("the accounts");
    assert_eq!(signed_in.into_keys().collect::<Vec<_>>(), [1]);
    close(services);
}

/// The map has its places, Sydney's aside, and the pictures their files, drawn and not downloaded.
#[test]
fn unit_places_prices_and_pictures_are_there_from_the_start() {
    let (_scratch, folder, services) = opened(&[]);
    let tournaments = services.board.regionals().expect("tournaments");
    let unplaced: Vec<&str> = tournaments
        .iter()
        .filter(|t| t.coordinates.is_none())
        .map(|t| t.regional.venue.as_str())
        .collect();
    assert_eq!(
        unplaced,
        ["Sydney, Australia"],
        "the one the geocoder can't find"
    );
    for kind in ["prize_pictures", "product_pictures"] {
        let files = std::fs::read_dir(folder.root().join(kind)).expect(kind);
        let pictures: Vec<_> = files.map(|file| file.expect("a file").path()).collect();
        assert!(!pictures.is_empty(), "{kind}");
        for picture in pictures {
            let picture = image::open(&picture).expect("a whole picture");
            assert_eq!((picture.width(), picture.height()), (240, 240));
        }
    }
    close(services);
}

#[test]
fn unit_a_folder_is_filled_once() {
    let (_scratch, folder, services) = opened(&[]);
    let players = services.players.all().expect("players");
    let runs = services
        .board
        .last_run()
        .expect("the log")
        .map(|run| run.id);
    services
        .settings
        .update(&mut |settings| "nord".clone_into(&mut settings.theme))
        .expect("changed");
    close(services);
    let again = open(&folder, &[]).expect("the demo opens again");
    assert_eq!(again.players.all().expect("players"), players);
    assert_eq!(
        again.board.last_run().expect("the log").map(|run| run.id),
        runs
    );
    assert_eq!(again.settings.current().theme, "nord");
    close(again);
}

#[test]
fn unit_a_twist_goes_by_its_name_and_an_unknown_one_is_refused() {
    assert_eq!(Twist::parse(""), Ok(vec![]));
    let both = Twist::parse("unlicensed, new-version");
    assert_eq!(both, Ok(vec![Twist::Unlicensed, Twist::NewVersion]));
    assert!(Twist::parse("unlicenced").is_err());
    assert_eq!(Twist::parse("slow-vault"), Ok(vec![Twist::SlowVault]));
}

/// In a world with a slow credential store a save takes its time, and is written down when asked and when kept.
#[test]
fn unit_a_slow_vault_takes_its_time_and_says_when_a_secret_is_kept() {
    let (_scratch, folder) = folder();
    let outside = Arc::new(Outside::of(&folder));
    let tcg_plus = accounts::tcg_plus(&outside);
    let made = accounts::accounts(
        &outside,
        &LicenceWorld::new(),
        &[Twist::SlowVault],
        tcg_plus,
    );
    let began = std::time::Instant::now();
    made.vault.set("telegram_token", "a token").expect("kept");
    assert!(began.elapsed() >= accounts::VAULT_PACE);
    let noted: Vec<_> = outside::asked(folder.root())
        .into_iter()
        .map(|(_, what)| what)
        .collect();
    let tail = &noted[noted.len() - 2..];
    let expected = [
        serde_json::json!({"write": "telegram_token"}),
        serde_json::json!({"written": "telegram_token"}),
    ];
    assert_eq!(tail, expected);
}

#[test]
fn unit_an_unlicensed_world_is_activated_with_the_test_key() {
    let (_scratch, _, services) = opened(&[Twist::Unlicensed]);
    assert!(!services.licence.status().licensed());
    let status = services.licence.activate(KEY).expect("activated");
    assert!(status.licensed());
    close(services);
}

/// What the app says while it downloads: the window is told of every step.
#[test]
fn test_an_install_in_progress_refreshes_the_window() {
    let (_scratch, folder, services) = opened(&[Twist::NewVersion]);
    let told = Arc::new(AtomicUsize::new(0));
    let heard = told.clone();
    let frame = crate::window::frame(&services);
    frame.data.on_change(Arc::new(move || {
        heard.fetch_add(1, Ordering::SeqCst);
    }));
    let offered = services.updates.check().offered.expect("a newer version");
    assert!(services.installs.offers(Some(&offered)));
    std::fs::write(folder.root().join(pc::FINISH_DOWNLOAD), "").expect("a file");
    let before = told.load(Ordering::SeqCst);
    services.installs.prepare(&offered);
    let during = told.load(Ordering::SeqCst) - before;
    assert!(during >= 2, "told {during} times");
    close(services);
}

fn message() -> Message {
    Message {
        title: "An alert".to_owned(),
        ..Message::default()
    }
}

/// Asks every port once for what would reach outside.
fn ask_the_web(adapters: &Adapters) {
    let sources = &adapters.sources;
    let url = sources.site.events_url().to_owned();
    sources.site.fetch_event_pages().expect("pages");
    sources.products.fetch_products().expect("products");
    sources
        .ticket_pages
        .read("https://reg.test/porto-masters")
        .expect("a page");
    let search = StoreSearch {
        centre: NEAR,
        radius_km: 100,
        first_day: date(2026, 10, 4),
        last_day: date(2026, 12, 3),
    };
    sources.store_events.search(&search).expect("events");
    sources.store_details.details(101).expect("a page");
    sources.geocoder.locate("Porto, Portugal").expect("a place");
    let tile = TileKey::new(TileLayer::Base(Shade::Dark), 3, 4, 2);
    let tile = sources.tiles.tile(tile).expect("a tile");
    assert_eq!(tile.rgba.len(), 4 * 256 * 256);
    sources.releases.latest().expect("a release");
    adapters.pictures.prizes.download(&url).expect("drawn");
    let unsaved = adapters.pictures.unsaved.read(&url).expect("drawn");
    let unsaved = image::load_from_memory(&unsaved).expect("a picture");
    assert_eq!((unsaved.width(), unsaved.height()), (240, 240));
}

fn ask_the_accounts(adapters: &Adapters) {
    let accounts = &adapters.accounts;
    accounts.tcg_plus.account("token-1").expect("Ana");
    accounts.sign_in.capture(None).expect("a session");
    let token = tcg_plus_token(1);
    assert_eq!(accounts.vault.get(&token).as_deref(), Ok("token-1"));
    let body = serde_json::json!({});
    let _refused = accounts.licence.server.post("/api/v1/activate", &body);
}

fn ask_the_pc(adapters: &Adapters) {
    let (settings, system) = (Settings::default(), &adapters.system);
    for channel in &adapters.channels.notifiers {
        channel.send(&message(), &settings).expect("sent");
    }
    adapters
        .channels
        .chat_finder
        .find_chat_id()
        .expect("a chat");
    system.autostart.enable().expect("enabled");
    let browsers = system.browsers.installed();
    let opened = system.browsers.launch(&browsers[0], "https://reg.test/1");
    opened.expect("opened");
    system.tray.relabel();
    system.folders.open(Path::new("logs")).expect("shown");
    let installed = system
        .installer
        .start(Path::new("new"), Path::new("app"), "1.0.0");
    installed.expect("installed");
}

/// Every port that reaches outside is answered here: nothing of it leaves the folder but as a line of its record.
#[test]
fn unit_every_port_that_reaches_outside_is_a_stand_in_that_writes_it_down() {
    let (_scratch, folder) = folder();
    let (_, adapters) = Demo::make(&folder, &[Twist::NewVersion]);
    ask_the_web(&adapters);
    ask_the_accounts(&adapters);
    ask_the_pc(&adapters);
    let asked = outside::asked(folder.root());
    let ports: BTreeSet<&str> = asked.iter().map(|(port, _)| port.as_str()).collect();
    let expected = [
        "TCG+",
        "browser",
        "credential store",
        "email",
        "folder",
        "geocoder",
        "licence server",
        "map tiles",
        "picture address",
        "pictures",
        "product list",
        "releases",
        "sent",
        "sign-in window",
        "site",
        "start at logon",
        "store event page",
        "store events",
        "telegram",
        "telegram chat",
        "ticket page",
        "toast",
        "tray",
        "update install",
    ];
    assert_eq!(ports, BTreeSet::from(expected));
    let record = std::fs::read_to_string(folder.root().join(outside::FILE)).expect("the record");
    assert!(
        !record.contains("token-1"),
        "a secret is never written down"
    );
}

#[test]
fn unit_start_at_logon_changes_only_the_stand_in() {
    let (_scratch, folder, services) = opened(&[]);
    services
        .start_at_logon
        .set(Switch::On)
        .expect("switched on");
    let asked = outside::asked(folder.root());
    let written = asked
        .iter()
        .any(|(port, what)| port == "start at logon" && what == "write");
    assert!(written && services.settings.current().start_at_logon);
    close(services);
}

/// The stand-ins are built of the model's fakes alone: no source of this module names an adapter that reaches the
/// web, the registry, the credential store or the screen.
#[test]
fn unit_the_demo_names_no_real_adapter() {
    const SOURCES: [(&str, &str); 9] = [
        ("demo.rs", include_str!("../demo.rs")),
        ("accounts.rs", include_str!("accounts.rs")),
        ("data.rs", include_str!("data.rs")),
        ("outside.rs", include_str!("outside.rs")),
        ("pc.rs", include_str!("pc.rs")),
        ("pictures.rs", include_str!("pictures.rs")),
        ("release.rs", include_str!("release.rs")),
        ("saves.rs", include_str!("saves.rs")),
        ("web.rs", include_str!("web.rs")),
    ];
    const REAL: [&str; 11] = [
        "bounty_board_clavren",
        "bounty_board_geocode",
        "bounty_board_http",
        "bounty_board_map_tiles",
        "bounty_board_notify",
        "bounty_board_official_site",
        "bounty_board_pictures",
        "bounty_board_releases",
        "bounty_board_sign_in",
        "bounty_board_tcg_plus",
        "bounty_board_vault",
    ];
    for (name, source) in SOURCES {
        for real in REAL {
            assert!(!source.contains(real), "{name} uses {real}");
        }
        let windows = source
            .lines()
            .filter(|line| line.contains("bounty_board_windows"));
        // the real icon is the tray twist's: it shows on this computer and reaches nothing outside it
        let allowed = [
            "use bounty_board_windows::tray::{TrayBackend, TrayMenu};",
            "use bounty_board_windows::tray::SystemTray;",
        ];
        for line in windows {
            assert!(allowed.contains(&line), "{name}: {line}");
        }
    }
}

#[test]
fn unit_the_made_up_licence_server_keeps_its_own_clock_and_store() {
    let (_scratch, folder) = folder();
    let outside = Arc::new(Outside::of(&folder));
    let world = LicenceWorld::new();
    let made = accounts::accounts(&outside, &world, &[], accounts::tcg_plus(&outside));
    assert_eq!(
        made.licence.clock.now(),
        bounty_board_core::testing::start()
    );
    assert_eq!(made.licence.store.load(), Ok(None));
    assert_eq!(data::vault().secrets.lock().expect("secrets").len(), 2);
}
