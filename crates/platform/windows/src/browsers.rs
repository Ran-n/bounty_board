/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:51.985009
+ Revised: 	2026/12/16 00:48:14.190598
*/

//! The installed browsers, from the registry: those Windows lists under `SOFTWARE\Clients\StartMenuInternet`
//! (where its own "Default apps" page finds them), per user first, then for the whole machine. A link opens by
//! starting the browser's program with the link as its only argument.

use crate::{
    process::{CREATE_NEW_PROCESS_GROUP, DETACHED_PROCESS, Launch, Spawner},
    registry::{Hive, RegKey, Registry, is_missing},
};
use bounty_board_core::{text::strip, web_links::is_web_link};
use bounty_board_settings::{BrowserCatalog, BrowserLaunchError, InstalledBrowser};
use bounty_board_update::python_text::quoted;
use std::{path::PathBuf, sync::Arc};

const TARGET: &str = "bounty_board::browsers";

pub const CLIENTS_KEY: &str = r"SOFTWARE\Clients\StartMenuInternet";
pub const COMMAND_KEY: &str = r"shell\open\command";
/// The browser starts on its own: no console, and closing the app doesn't close it.
pub const DETACHED: u32 = DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP;

/// The program an open command runs: the quoted first token, or everything up to the first `.exe` (white space
/// around the command stripped as Python's `str.strip` strips it).
pub fn executable(command: &str) -> Option<PathBuf> {
    let command = strip(command);
    if let Some(rest) = command.strip_prefix('"') {
        let end = rest.find('"')?;
        return (end > 0).then(|| PathBuf::from(&rest[..end]));
    }
    let end = exe_at(command)?;
    (end > 0).then(|| PathBuf::from(command.chars().take(end + 4).collect::<String>()))
}

/// Where the first `.exe` starts, in characters, as Python finds it: in the lowercased command, whose index is then
/// counted in the command itself. A letter that lowercases to two (`İ`) moves the cut one character later, as it
/// does in Python; counting characters, never bytes, keeps every cut on a character.
fn exe_at(command: &str) -> Option<usize> {
    let lowered = command.to_lowercase();
    let byte = lowered.find(".exe")?;
    Some(lowered[..byte].chars().count())
}

/// [`BrowserCatalog`] on the registry; links open through `spawner`.
pub struct RegistryBrowsers {
    registry: Arc<dyn Registry>,
    spawner: Arc<dyn Spawner>,
}

impl RegistryBrowsers {
    pub fn new(registry: Arc<dyn Registry>, spawner: Arc<dyn Spawner>) -> Self {
        Self { registry, spawner }
    }

    fn hive(&self, hive: Hive) -> Vec<InstalledBrowser> {
        let keys = match self.registry.subkeys(RegKey::new(hive, CLIENTS_KEY)) {
            Ok(keys) => keys,
            Err(error) if is_missing(&error) => {
                tracing::debug!(target: TARGET, "no browsers registered under {}", hive.label());
                return Vec::new();
            }
            Err(error) => {
                tracing::warn!(target: TARGET, "could not read the browsers under {}: {error}", hive.label());
                return Vec::new();
            }
        };
        keys.iter()
            .filter_map(|key| self.browser(hive, key))
            .collect()
    }

    fn browser(&self, hive: Hive, key: &str) -> Option<InstalledBrowser> {
        let Ok((name, command)) = self.name_and_command(hive, key) else {
            tracing::debug!(target: TARGET, "browser {key} has no open command; skipped");
            return None;
        };
        let Some(program) = executable(&command) else {
            tracing::debug!(target: TARGET, "browser {key}: can't read the command {}; skipped", quoted(&command));
            return None;
        };
        if !program.is_file() {
            tracing::debug!(target: TARGET, "browser {key}: {} doesn't exist; skipped", program.display());
            return None;
        }
        Some(InstalledBrowser {
            key: key.to_owned(),
            name: if name.is_empty() {
                key.to_owned()
            } else {
                name
            },
            executable: program,
        })
    }

    /// The name a browser's key gives it and its open command (each `""` when the key has no default value);
    /// an error when either key isn't there.
    fn name_and_command(&self, hive: Hive, key: &str) -> std::io::Result<(String, String)> {
        let entry = format!(r"{CLIENTS_KEY}\{key}");
        let name = self.default_value(hive, &entry)?;
        let command = self.default_value(hive, &format!(r"{entry}\{COMMAND_KEY}"))?;
        Ok((name, command))
    }

    /// The key's default value, stripped as Python strips it; `""` when it has none. Any other failure (no such
    /// key) is an error.
    fn default_value(&self, hive: Hive, path: &str) -> std::io::Result<String> {
        let key = RegKey::new(hive, path);
        match self.registry.read(key, "") {
            Ok(value) => Ok(strip(&value).to_owned()),
            Err(error) if is_missing(&error) && self.registry.subkeys(key).is_ok() => {
                Ok(String::new())
            }
            Err(error) => Err(error),
        }
    }
}

impl BrowserCatalog for RegistryBrowsers {
    fn installed(&self) -> Vec<InstalledBrowser> {
        let mut found: Vec<InstalledBrowser> = Vec::new();
        for hive in [Hive::CurrentUser, Hive::LocalMachine] {
            for browser in self.hive(hive) {
                // The per-user entry wins.
                if !found.iter().any(|known| known.key == browser.key) {
                    found.push(browser);
                }
            }
        }
        found
    }

    fn launch(&self, browser: &InstalledBrowser, url: &str) -> Result<(), BrowserLaunchError> {
        let refused = |reason: String| BrowserLaunchError {
            browser: browser.name.clone(),
            reason,
        };
        // "-flag" would be read by the browser as an option, "file:" opens local files. Never the link in the
        // log: logs go into diagnostics.
        if !is_web_link(url) {
            tracing::warn!(target: TARGET, "refusing to open a link that isn't http(s) in {}", browser.name);
            return Err(refused("not an http(s) link".to_owned()));
        }
        // An argument of its own, never a shell string: the link can't become part of a command.
        let launch = Launch::new(&browser.executable, [url], DETACHED);
        self.spawner
            .spawn(&launch)
            .map_err(|error| refused(error.to_string()))
    }
}
