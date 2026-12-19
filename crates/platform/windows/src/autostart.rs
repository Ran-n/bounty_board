/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:51.877446
+ Revised: 	2026/12/15 20:49:51.877446
*/

//! Start at logon through the per-user Run key (no admin rights needed), under the 0.x app's value name, so an
//! updated copy finds and keeps the entry the user turned on.
//!
//! The entry starts this program with `--minimized` (hidden in the tray). A 0.x copy built by Flet saved a
//! different command: its shipped `pythonw.exe` starting `bounty-board.exe` with `BOUNTY_BOARD_MINIMIZED=1`, since
//! that executable took no arguments. After the bridge update that interpreter is gone, so such an entry
//! ([`is_legacy_entry`]) would start nothing: [`RegistryAutostart::carry_over`] rewrites it to this app's command.

use crate::registry::{RegKey, Registry, is_missing};
use bounty_board_settings::Autostart;
use std::{io, path::Path, sync::Arc};

const TARGET: &str = "bounty_board::autostart";

pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const VALUE_NAME: &str = "BountyBoard";
/// The option that starts the app hidden in the tray.
pub const MINIMIZED_OPTION: &str = "--minimized";

/// The command that starts `executable` hidden in the tray: the program quoted, then `--minimized` (the shape the
/// 0.x app saved when run from source, so its entries for the same program still count as on).
pub fn launch_command(executable: &Path) -> String {
    format!("\"{}\" {MINIMIZED_OPTION}", executable.display())
}

/// Whether `command` is the start-at-logon entry a 0.x copy built by Flet saved for the app in `folder`: its
/// `pythonw.exe` starting that folder's `bounty-board.exe` with the logon flag set.
pub fn is_legacy_entry(command: &str, folder: &Path) -> bool {
    let launcher = format!("\"{}\" -c ", folder.join("pythonw.exe").display());
    let executable = folder.join("bounty-board.exe").display().to_string();
    let quoted = [
        format!("r'{executable}'"),
        format!("'{}'", python_escaped(&executable)),
    ];
    command.starts_with(&launcher)
        && command.contains("BOUNTY_BOARD_MINIMIZED")
        && quoted
            .iter()
            .any(|literal| command.contains(&format!("subprocess.Popen([{literal}])")))
}

/// `text` as the 0.x launcher escaped a path with an apostrophe in it.
fn python_escaped(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\'', "\\'")
}

/// [`Autostart`] on the per-user Run key.
pub struct RegistryAutostart {
    registry: Arc<dyn Registry>,
    command: String,
}

impl RegistryAutostart {
    /// The entry on `registry` that runs `command`.
    pub fn new(registry: Arc<dyn Registry>, command: impl Into<String>) -> Self {
        Self {
            registry,
            command: command.into(),
        }
    }

    /// The entry on the real registry that starts the running program minimized.
    #[cfg(windows)]
    pub fn system() -> io::Result<Self> {
        let executable = std::env::current_exe()?;
        Ok(Self::new(
            Arc::new(crate::registry::WinRegistry::new()),
            launch_command(&executable),
        ))
    }

    pub fn command(&self) -> &str {
        &self.command
    }

    fn saved(&self) -> io::Result<Option<String>> {
        match self.registry.read(RegKey::user(RUN_KEY), VALUE_NAME) {
            Ok(value) => Ok(Some(value)),
            Err(error) if is_missing(&error) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Rewrites a 0.x copy's entry for the app in `folder` to this app's command; whether it did. Run once at
    /// start: the entry was on, so it stays on, now starting a program that exists.
    pub fn carry_over(&self, folder: &Path) -> io::Result<bool> {
        let Some(saved) = self.saved()? else {
            return Ok(false);
        };
        if saved == self.command || !is_legacy_entry(&saved, folder) {
            return Ok(false);
        }
        self.enable()?;
        tracing::info!(target: TARGET, "the 0.x start-at-logon entry now starts {}", self.command);
        Ok(true)
    }
}

impl Autostart for RegistryAutostart {
    fn is_enabled(&self) -> io::Result<bool> {
        Ok(self.saved()?.is_some_and(|saved| saved == self.command))
    }

    fn enable(&self) -> io::Result<()> {
        self.registry
            .write(RegKey::user(RUN_KEY), VALUE_NAME, &self.command)?;
        tracing::info!(target: TARGET, "start at logon enabled: {}", self.command);
        Ok(())
    }

    fn disable(&self) -> io::Result<()> {
        match self.registry.delete(RegKey::user(RUN_KEY), VALUE_NAME) {
            Ok(()) => {
                tracing::info!(target: TARGET, "start at logon disabled");
                Ok(())
            }
            Err(error) if is_missing(&error) => {
                tracing::debug!(target: TARGET, "start at logon was not registered");
                Ok(())
            }
            Err(error) => Err(error),
        }
    }
}
