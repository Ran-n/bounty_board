/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:04.568152
+ Revised: 	2026/12/15 13:51:29.835209
*/

//! Ported from `tests/application/test_browsers.py`: which browser opens links: the sorted list, the saved
//! choice, a choice that is no longer installed, and launch failures.

use crate::browsers::Browsers;
use crate::ports::{BrowserLaunchError, InstalledBrowser};
use crate::repository::SettingsRepository;
use crate::testing::{FakeBrowserCatalog, FakeSettings};
use bounty_board_core::log_capture::logs_at;
use std::{path::PathBuf, sync::Arc};

fn browser(key: &str, name: &str, exe: &str) -> InstalledBrowser {
    InstalledBrowser {
        key: key.to_owned(),
        name: name.to_owned(),
        executable: PathBuf::from(exe),
    }
}

fn firefox() -> InstalledBrowser {
    browser("FIREFOX.EXE", "Firefox", "C:/ff/firefox.exe")
}

struct World {
    catalog: Arc<FakeBrowserCatalog>,
    settings: Arc<FakeSettings>,
    browsers: Browsers,
}

fn world() -> World {
    let catalog = Arc::new(FakeBrowserCatalog::new(vec![
        firefox(),
        browser("Google Chrome", "Google Chrome", "C:/gc/chrome.exe"),
        browser("Brave", "brave", "C:/b/brave.exe"),
    ]));
    let settings = Arc::new(FakeSettings::default());
    let browsers = Browsers::new(catalog.clone(), settings.clone());
    World {
        catalog,
        settings,
        browsers,
    }
}

#[test]
fn test_installed_is_sorted_by_name_ignoring_case() {
    let names: Vec<String> = world()
        .browsers
        .installed()
        .into_iter()
        .map(|b| b.name)
        .collect();
    assert_eq!(names, ["brave", "Firefox", "Google Chrome"]);
}

#[test]
fn test_with_nothing_saved_links_use_the_default() {
    let w = world();
    assert!(w.browsers.chosen().is_none() && !w.browsers.missing());
    assert_eq!(w.browsers.open("https://x.test"), Ok(false));
    assert!(w.catalog.launches().is_empty());
}

#[test]
fn test_the_chosen_browser_opens_links() {
    let w = world();
    assert_eq!(w.browsers.choose("FIREFOX.EXE"), Ok(()));
    assert_eq!(w.browsers.chosen(), Some(firefox()));
    assert_eq!(w.browsers.open("https://x.test/a"), Ok(true));
    assert_eq!(
        w.catalog.launches(),
        [("FIREFOX.EXE".to_owned(), "https://x.test/a".to_owned())]
    );
}

#[test]
fn test_a_saved_browser_that_is_gone_falls_back_and_warns_once() {
    let w = world();
    w.settings
        .update(&mut |s| s.browser = "Opera".to_owned())
        .unwrap_or_else(|error| panic!("{error}"));
    let ((), logged) = logs_at(tracing::Level::WARN, || {
        assert!(w.browsers.chosen().is_none());
        assert_eq!(w.browsers.open("https://x.test"), Ok(false));
    });
    assert!(w.browsers.missing());
    assert!(w.catalog.launches().is_empty());
    let warnings: Vec<&str> = logged
        .lines()
        .filter(|line| line.contains("not installed"))
        .collect();
    assert!(
        warnings.len() == 1 && warnings[0].contains("Opera"),
        "{logged}"
    );
    assert_eq!(w.settings.current().browser, "Opera"); // kept for when it is reinstalled
}

#[test]
fn test_choose_saves_and_an_empty_key_clears() {
    let w = world();
    assert_eq!(w.browsers.choose("Brave"), Ok(()));
    assert_eq!(w.settings.current().browser, "Brave");
    assert_eq!(w.browsers.choose(""), Ok(()));
    assert!(w.settings.current().browser.is_empty() && w.browsers.chosen().is_none());
}

#[test]
fn test_a_launch_failure_propagates() {
    let w = world();
    assert_eq!(w.browsers.choose("FIREFOX.EXE"), Ok(()));
    let failure = BrowserLaunchError {
        browser: "Firefox".to_owned(),
        reason: "access denied".to_owned(),
    };
    w.catalog.fail_with(failure.clone());
    let refused = w.browsers.open("https://x.test");
    assert_eq!(refused, Err(failure));
    assert!(refused.is_err_and(|error| error.to_string().contains("Firefox")));
}
