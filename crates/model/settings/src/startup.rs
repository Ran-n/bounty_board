/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:04.314281
+ Revised: 	2026/12/15 12:57:04.314281
*/

//! Use case: the "start at logon" preference, kept in sync with the OS.

use crate::ports::Autostart;
use crate::repository::{SettingsLocked, SettingsRepository};
use std::{io, sync::Arc};

const TARGET: &str = "bounty_board::startup";

/// On or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    On,
    Off,
}

impl From<bool> for Switch {
    fn from(on: bool) -> Self {
        if on { Self::On } else { Self::Off }
    }
}

/// Start at logon could not be turned on or off.
#[derive(Debug, thiserror::Error)]
pub enum StartAtLogonError {
    /// Windows refused the change of its start-at-logon entry.
    #[error("{0}")]
    Os(#[from] io::Error),
    /// The settings file was locked at start-up.
    #[error("{0}")]
    Settings(#[from] SettingsLocked),
}

/// Start at logon: the setting and the OS entry together.
pub struct StartAtLogon {
    autostart: Arc<dyn Autostart>,
    settings: Arc<dyn SettingsRepository>,
}

impl StartAtLogon {
    pub fn new(autostart: Arc<dyn Autostart>, settings: Arc<dyn SettingsRepository>) -> Self {
        Self {
            autostart,
            settings,
        }
    }

    /// Registers (or removes) the OS entry, then saves the setting.
    pub fn set(&self, switch: Switch) -> Result<(), StartAtLogonError> {
        match switch {
            Switch::On => self.autostart.enable()?,
            Switch::Off => self.autostart.disable()?,
        }
        let on = switch == Switch::On;
        self.settings.update(&mut |s| s.start_at_logon = on)?;
        Ok(())
    }

    /// Re-registers when the setting is on but the OS entry is missing or stale (e.g. the app moved), and removes
    /// an entry the setting doesn't want.
    pub fn sync(&self) -> io::Result<()> {
        let wanted = self.settings.current().start_at_logon;
        let registered = self.autostart.is_enabled()?;
        if wanted && !registered {
            tracing::info!(target: TARGET, "start at logon entry missing or stale; re-registering");
            self.autostart.enable()?;
        } else if !wanted && registered {
            self.autostart.disable()?;
        }
        Ok(())
    }
}
