/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:39:27.659537
+ Revised: 	2026/12/24 19:21:24.283641
*/

//! The real composition's wiring: what each adapter is given and where it keeps its files.

use super::{built_on, nowhere, scratch, variables};
use crate::composition::{
    self, Adapters, Reach,
    real::{Ground, pc, web},
};
use crate::{one_language::Scratch, paths::DataFolder};
use bounty_board_http::{Client, Route, testing::Reply, testing::Server};
use bounty_board_official_site::Browser;
use bounty_board_products::TicketPages;
use bounty_board_releases::{GITHUB_URL, GITLAB_RELEASES_ENV, GITLAB_URL, RELEASES_ENV};
use bounty_board_sign_in::child::READ_PAGE;
use bounty_board_update::names::{Build, TARGET};
use bounty_board_windows::{
    Packaged, RegKey, Registry, app_version, installed, packaged::EXECUTABLE, registry::Hive,
};
use rusqlite::{Connection, OpenFlags};
use std::{collections::BTreeSet, io, path::PathBuf, sync::Arc};

/// The tables `schema.sql` creates: the schema the database crate migrates to, as Python's `Base.metadata`.
fn schema_tables() -> BTreeSet<String> {
    include_str!("../../../../../../platform/database/src/schema.sql")
        .lines()
        .filter_map(|line| line.strip_prefix("CREATE TABLE "))
        .filter_map(|rest| rest.split_whitespace().next())
        .map(|name| name.trim_matches('"').to_owned())
        .collect()
}

#[test]
fn test_build_migrates_the_database_and_wires_every_service() {
    let (_scratch, folder) = scratch();
    let built = built_on(&folder, &nowhere());
    let services = &built.services;
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY;
    let database = Connection::open_with_flags(folder.database(), flags).expect("the database");
    let mut query = database
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
        .expect("a query");
    let names = query.query_map([], |row| row.get::<_, String>(0));
    let tables: BTreeSet<String> = names
        .expect("the tables")
        .map(|name| name.expect("a name"))
        .collect();
    let expected = schema_tables();
    assert!(
        expected.len() > 20 && expected.contains("ticket_price"),
        "{expected:?}"
    );
    assert!(
        expected.is_subset(&tables),
        "missing: {:?}",
        expected.difference(&tables)
    );
    assert_eq!(services.data_folder, folder.root());
    assert!(services.board.store_events(None).expect("read").is_empty());
    assert!(services.board.notifications().expect("read").is_empty());
    assert!(!services.scheduler.checking() && services.store_pages.last_read(1).is_none());
    assert!(
        !folder.settings().exists(),
        "nothing written until something changes"
    );
}

#[test]
fn test_the_page_window_is_wired_into_the_ticket_pages() {
    let (_scratch, folder) = scratch();
    let built = built_on(&folder, &nowhere());
    let window = &built.window;
    assert_eq!(window.storage(), folder.root().join("page_window"));
    assert_eq!(window.log_file(), folder.logs().join("page-window.log"));
    let command = window.command_line();
    assert_eq!(command.last().map(String::as_str), Some(READ_PAGE));
    let program = std::env::current_exe().expect("this program");
    assert_eq!(command.first().map(String::as_str), program.to_str());
    let browser: Arc<dyn Browser> = window.clone();
    let given = built.pages.browser().expect("a browser for the bot walls");
    assert!(
        Arc::ptr_eq(given, &browser),
        "the window the shutdown closes"
    );
    let pages: Arc<dyn TicketPages> = built.pages.clone();
    assert!(
        Arc::ptr_eq(built.services.prices.pages(), &pages),
        "the prices read them"
    );
}

#[test]
fn test_the_update_check_reads_github_and_is_run_by_the_scheduler() {
    let reach = Reach {
        variables: variables(&[]),
        ..nowhere()
    };
    assert_eq!(web::release_addresses(&reach), [GITHUB_URL, GITLAB_URL]);
    let feed = Server::start(|_| Reply::json(200, "[]"));
    let local = Reach {
        route: Route::Direct,
        variables: variables(&[
            (RELEASES_ENV, &feed.url("/latest.json")),
            (GITLAB_RELEASES_ENV, &feed.url("/gitlab.json")),
        ]),
        ..nowhere()
    };
    let (_scratch, folder) = scratch();
    let built = built_on(&folder, &local);
    assert_eq!(built.services.updates.current_version(), app_version());
    // The tests run from source, where the scheduler asks no forge (docs/design-decisions.md, "A build from source
    // offers nothing about new versions"); the check it runs in a release build is wired all the same.
    built.services.scheduler.run_once().expect("an iteration");
    assert_eq!(feed.count("/latest.json"), 0, "{:?}", feed.requests());
    built.services.updates.check();
    assert_eq!(feed.count("/latest.json"), 1, "{:?}", feed.requests());
}

/// A registry holding only the installer's record, for an install in the folder it names.
struct InstalledIn(Hive, PathBuf);

impl Registry for InstalledIn {
    fn read(&self, key: RegKey<'_>, name: &str) -> io::Result<String> {
        if key == RegKey::new(self.0, installed::UNINSTALL_KEY) && name == "InstallLocation" {
            return Ok(format!("{}\\", self.1.display()));
        }
        Err(io::ErrorKind::NotFound.into())
    }
    fn write(&self, _: RegKey<'_>, _: &str, _: &str) -> io::Result<()> {
        Err(io::ErrorKind::PermissionDenied.into())
    }
    fn delete(&self, _: RegKey<'_>, _: &str) -> io::Result<()> {
        Err(io::ErrorKind::NotFound.into())
    }
    fn subkeys(&self, _: RegKey<'_>) -> io::Result<Vec<String>> {
        Ok(Vec::new())
    }
}

#[test]
fn test_the_installers_copy_is_wired_to_take_the_setup_and_any_other_the_portable_program() {
    let (_scratch, folder) = scratch();
    let install = folder.root().join("Bounty Board");
    let copy_in = |hive: Hive, app: PathBuf| {
        let program = app.join(EXECUTABLE);
        std::fs::create_dir_all(&app).expect("its folder");
        std::fs::write(&program, "MZ").expect("its program");
        Reach {
            registry: Arc::new(InstalledIn(hive, install.clone())),
            packaged: Packaged::new(Some(TARGET), Some(program)),
            ..nowhere()
        }
    };
    let found = |all_users| {
        Some(installed::Install {
            location: install.join(""),
            all_users,
        })
    };
    let installed = copy_in(Hive::CurrentUser, install.join(installed::APP_SUBFOLDER));
    assert_eq!(installed.install(), found(false));
    let shared = copy_in(Hive::LocalMachine, install.join(installed::APP_SUBFOLDER));
    assert_eq!(shared.install(), found(true));
    let elsewhere = copy_in(Hive::CurrentUser, folder.root().join("Downloads"));
    for (reach, build) in [
        (&installed, Build::Setup),
        (&shared, Build::Setup),
        (&elsewhere, Build::Portable),
        (&nowhere(), Build::Portable),
    ] {
        assert_eq!(reach.build(), build);
        let ground = Ground {
            folder: &folder,
            client: Client::new(&reach.route).expect("a client"),
            reach,
        };
        assert_eq!(pc::system(&ground).installer.build(), build);
    }
}

/// The setup of a copy for one user never runs as an administrator: such a copy where only one can write is swapped.
#[test]
fn test_the_installers_copy_in_a_protected_folder_takes_the_portable_program() {
    let (_scratch, folder) = scratch();
    let install = folder.root().join("Bounty Board");
    let app = install.join(installed::APP_SUBFOLDER);
    std::fs::create_dir_all(&app).expect("its folder");
    std::fs::write(app.join(EXECUTABLE), "MZ").expect("its program");
    let reach = Reach {
        registry: Arc::new(InstalledIn(Hive::CurrentUser, install)),
        packaged: Packaged::new(Some(TARGET), Some(app.join(EXECUTABLE))),
        ..nowhere()
    };
    let user = std::env::var("USERNAME").expect("a user");
    let icacls = |arguments: &[&str]| {
        let done = std::process::Command::new("icacls")
            .arg(&app)
            .args(arguments)
            .output();
        assert!(done.expect("icacls").status.success(), "{arguments:?}");
    };
    icacls(&["/deny", &format!("{user}:(W)")]);
    let build = reach.build();
    icacls(&["/remove:d", &user]);
    assert_eq!(build, Build::Portable);
    assert_eq!(reach.build(), Build::Setup, "once it can be written");
}

#[test]
fn test_the_releases_address_can_be_replaced_for_tests() {
    let feeds = Server::start(|_| Reply::json(200, "[]"));
    let local = Reach {
        route: Route::Direct,
        variables: variables(&[
            (RELEASES_ENV, &feeds.url("/replaced/latest.json")),
            (GITLAB_RELEASES_ENV, &feeds.url("/replaced/gitlab.json")),
        ]),
        ..nowhere()
    };
    let (_scratch, folder) = scratch();
    let built = built_on(&folder, &local);
    built.services.updates.check();
    // both forges are asked at once, each at the address its variable names
    assert_eq!(
        feeds.count("/replaced/latest.json"),
        1,
        "{:?}",
        feeds.requests()
    );
    assert_eq!(
        feeds.count("/replaced/gitlab.json"),
        1,
        "{:?}",
        feeds.requests()
    );
}

#[test]
fn test_updates_go_in_the_data_folder_and_install_only_from_a_built_app() {
    let (_scratch, folder) = scratch();
    let built = built_on(&folder, &nowhere());
    let updates = folder.root().join("updates");
    assert_eq!(built.services.installs.updates_dir(), updates);
    assert!(
        !built.services.installs.supported(),
        "the tests run from source"
    );
}

/// Both were opened before anything could fail and handed to nobody: a failed start left them open.
#[test]
fn regression_a_build_that_fails_lets_go_of_the_database_and_the_connections() {
    let scratch = Scratch::make();
    let root = scratch.path().join("data");
    let folder = DataFolder::at(root.clone()).expect("the data folder");
    std::fs::write(folder.database(), b"not a database").expect("written");
    let adapters = Adapters::reaching(&folder, &nowhere()).expect("the adapters");
    let failed = composition::build(&folder, adapters);
    assert!(failed.is_err(), "a damaged database fails the build");
    drop(failed);
    std::fs::remove_dir_all(&root).expect("nothing holds the folder's files");
}

/// One client for every service: a picture not saved yet is read through the client the adapters were made on.
#[test]
fn unit_a_picture_not_saved_yet_is_read_through_the_apps_client() {
    let pictures = Server::start(|_| Reply::status(404));
    let local = Reach {
        route: Route::Direct,
        ..nowhere()
    };
    let (_scratch, folder) = scratch();
    let built = built_on(&folder, &local);
    let url = pictures.url("/prize.png");
    let read = built.services.unsaved_pictures.read(&url);
    assert!(read.is_err(), "nothing there");
    assert_eq!(pictures.count("/prize.png"), 1, "{:?}", pictures.requests());
}
