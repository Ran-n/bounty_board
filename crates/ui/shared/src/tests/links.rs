/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:14.314954
+ Revised: 	2026/12/20 02:48:14.314954
*/

//! The ported cases of `tests/ui/test_browser.py`, `test_ui_fixes.py` and `test_save_failures_and_log_privacy.py`
//! about opening links.

use super::{told, window};
use crate::{links, messages::Kind};
use bounty_board_core::log_capture::logs_at;
use bounty_board_settings::{
    Browsers,
    ports::{BrowserLaunchError, InstalledBrowser},
    testing::{FakeBrowserCatalog, FakeSettings},
};
use gpui::TestAppContext;
use std::sync::Arc;
use tracing::Level;

const PAGE: &str = "https://x.test/a";

/// Two browsers installed, `chosen` picked in Settings ("" = the default).
fn browsers(chosen: &str) -> (Arc<Browsers>, Arc<FakeBrowserCatalog>) {
    let installed = |key: &str, name: &str| InstalledBrowser {
        key: key.to_owned(),
        name: name.to_owned(),
        executable: format!("C:/b/{name}.exe").into(),
    };
    let both = vec![
        installed("FIREFOX.EXE", "Firefox"),
        installed("Brave", "Brave"),
    ];
    let catalog = Arc::new(FakeBrowserCatalog::new(both));
    let settings = Arc::new(FakeSettings::default());
    let browsers = Browsers::new(Arc::clone(&catalog) as _, settings);
    browsers.choose(chosen).expect("settings that save");
    (Arc::new(browsers), catalog)
}

fn open(browsers: &Arc<Browsers>, url: &str, cx: &mut TestAppContext) {
    bounty_board_i18n::choose("en");
    cx.update(|cx| links::open(browsers, url, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn test_open_url_uses_the_chosen_browser(cx: &mut TestAppContext) {
    let (browsers, catalog) = browsers("Brave");
    open(&browsers, PAGE, cx);
    assert_eq!(catalog.launches(), [("Brave".to_owned(), PAGE.to_owned())]);
    assert_eq!(cx.opened_url(), None);
}

#[gpui::test]
fn test_open_url_without_a_choice_uses_the_default(cx: &mut TestAppContext) {
    let (browsers, catalog) = browsers("");
    open(&browsers, PAGE, cx);
    assert_eq!(catalog.launches(), []);
    assert_eq!(cx.opened_url().as_deref(), Some(PAGE));
}

#[gpui::test]
fn test_a_web_link_still_opens(cx: &mut TestAppContext) {
    open(&browsers("").0, "https://example.test/a", cx);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.test/a"));
    assert_eq!(told(cx), []);
}

#[gpui::test]
fn test_a_launch_failure_says_so_and_opens_in_the_default(cx: &mut TestAppContext) {
    window(cx);
    let (browsers, catalog) = browsers("FIREFOX.EXE");
    catalog.fail_with(BrowserLaunchError {
        browser: "Firefox".to_owned(),
        reason: "access denied".to_owned(),
    });
    open(&browsers, PAGE, cx);
    let words = "Couldn't open Firefox. Opened in the default browser instead.";
    assert_eq!(told(cx), [(Kind::Failure, words.to_owned())]);
    assert_eq!(cx.opened_url().as_deref(), Some(PAGE));
}

/// After a refused link the system's launcher was still handed the same address.
#[gpui::test]
fn regression_a_link_that_is_not_a_web_address_opens_nothing(cx: &mut TestAppContext) {
    let (browsers, catalog) = browsers("Brave");
    let bad = [
        "-flag",
        "file:///C:/Windows/win.ini",
        "ms-settings:",
        " https://x.test",
        "javascript:1",
    ];
    for url in bad {
        let ((), log) = logs_at(Level::WARN, || open(&browsers, url, cx));
        assert!(log.contains("refused to open"), "{url}: {log}");
        let words = "This link was not opened: it is not a web address.";
        assert_eq!(told(cx), [(Kind::Failure, words.to_owned())], "{url}");
    }
    assert_eq!((catalog.launches(), cx.opened_url()), (vec![], None));
}

/// Every opened link and every refused one was logged whole, a venue's address included.
#[gpui::test]
fn regression_links_are_logged_by_host_only(cx: &mut TestAppContext) {
    const SECRET: &str = "Rua+Secreta+12";
    for chosen in ["", "Brave"] {
        let (browsers, _) = browsers(chosen);
        let ((), log) = logs_at(Level::DEBUG, || {
            open(
                &browsers,
                &format!("https://maps.test/search?q={SECRET}"),
                cx,
            );
            open(&browsers, &format!("file:///{SECRET}"), cx);
        });
        assert!(log.contains("maps.test"), "{log}");
        assert!(!log.contains(SECRET), "{log}");
    }
}
