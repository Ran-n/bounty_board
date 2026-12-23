/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:03.284981
+ Revised: 	2026/12/20 02:48:22.473826
*/

//! Use case: which browser opens the app's links. Empty in the settings means the Windows default browser; a saved
//! browser that is no longer installed falls back to the default too, and the setting is kept for when it
//! returns.

use crate::ports::{BrowserCatalog, BrowserLaunchError, InstalledBrowser};
use crate::repository::{SettingsLocked, SettingsRepository};
use bounty_board_core::{text, web_links::link_origin};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

const TARGET: &str = "bounty_board::browsers";

/// The browser that opens links.
pub struct Browsers {
    catalog: Arc<dyn BrowserCatalog>,
    settings: Arc<dyn SettingsRepository>,
    /// The missing-browser warning was logged this run.
    warned: AtomicBool,
}

impl Browsers {
    pub fn new(catalog: Arc<dyn BrowserCatalog>, settings: Arc<dyn SettingsRepository>) -> Self {
        Self {
            catalog,
            settings,
            warned: AtomicBool::new(false),
        }
    }

    /// The installed browsers, by name ignoring case.
    pub fn installed(&self) -> Vec<InstalledBrowser> {
        let mut browsers = self.catalog.installed();
        browsers.sort_by_key(|browser| text::casefold(&browser.name));
        browsers
    }

    /// The saved browser, or `None` for the Windows default (nothing saved, or no longer installed).
    pub fn chosen(&self) -> Option<InstalledBrowser> {
        let key = self.settings.current().browser.clone();
        if key.is_empty() {
            return None;
        }
        let found = self.catalog.installed().into_iter().find(|b| b.key == key);
        if found.is_none() && !self.warned.swap(true, Ordering::Relaxed) {
            tracing::warn!(target: TARGET, "chosen browser {key} is not installed; using the default");
        }
        found
    }

    /// A browser is saved but isn't installed any more.
    pub fn missing(&self) -> bool {
        let key = self.settings.current().browser.clone();
        !key.is_empty() && self.catalog.installed().iter().all(|b| b.key != key)
    }

    /// Saves the browser that opens links; an empty key means the Windows default.
    pub fn choose(&self, key: &str) -> Result<(), SettingsLocked> {
        self.settings
            .update(&mut |s| key.clone_into(&mut s.browser))?;
        self.warned.store(false, Ordering::Relaxed);
        let named = if key.is_empty() { "the default" } else { key };
        tracing::info!(target: TARGET, "links open in {named}");
        Ok(())
    }

    /// Opens `url` in the chosen browser; `Ok(false)` when the caller should use the default.
    pub fn open(&self, url: &str) -> Result<bool, BrowserLaunchError> {
        let Some(browser) = self.chosen() else {
            return Ok(false);
        };
        self.catalog.launch(&browser, url)?;
        // The host alone: a map link carries an address.
        tracing::debug!(target: TARGET, "opened a link on {} in {}", link_origin(url), browser.name);
        Ok(true)
    }
}
