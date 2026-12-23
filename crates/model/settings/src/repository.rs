/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:04.133234
+ Revised: 	2026/12/15 12:57:04.133234
*/

//! Port: the user's settings, kept somewhere ([`crate::JsonSettingsRepository`]: `settings.json`).

use crate::preferences::Settings;
use crate::writer::SaveError;
use bounty_board_i18n::Translator;
use std::{fmt, sync::Arc};

/// Told of every change, on the thread that made it.
pub type Listener = Box<dyn Fn(&Settings) + Send + Sync>;
/// Told when a change could not be written to the file, on the writer's thread.
pub type FailureListener = Box<dyn Fn(&SaveError) + Send + Sync>;

/// Why the settings in use are the defaults rather than the user's file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadProblem {
    /// The file stayed locked at start-up: defaults are in use and nothing is written over it this run.
    Locked,
    /// The file was unreadable and couldn't be moved aside either: the next save replaces it.
    Unmoved,
    /// The file was unreadable and was moved aside under this name.
    Reset { backup: String },
}

impl LoadProblem {
    /// What to tell the user, in `translator`'s language.
    pub fn text(&self, translator: &Translator) -> String {
        match self {
            Self::Locked => translator.t("settings.locked", &[]),
            Self::Unmoved => translator.t("settings.reset_unmoved", &[]),
            Self::Reset { backup } => translator.t("settings.reset", &[("backup", backup)]),
        }
    }
}

/// A change refused because the file was locked at start-up: saving the defaults then would replace the user's
/// settings. Its text is for the user, in the language in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub struct SettingsLocked;

impl fmt::Display for SettingsLocked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&bounty_board_i18n::t("settings.locked_save"))
    }
}

/// Port: the settings in use, how to change them, and who is told.
pub trait SettingsRepository: Send + Sync {
    /// The settings in use.
    fn current(&self) -> Arc<Settings>;

    /// Why the defaults are in use instead of the user's file, if they are.
    fn load_problem(&self) -> Option<LoadProblem>;

    /// [`load_problem`](Self::load_problem) in words, in the language in use; empty when the file loaded fine.
    fn load_error(&self) -> String {
        self.load_problem()
            .map(|problem| problem.text(bounty_board_i18n::shared()))
            .unwrap_or_default()
    }

    /// Applies `change` now and returns the new settings; the file is written later, in the background. Refused
    /// (nothing is changed) when the file was locked at start-up.
    fn update(
        &self,
        change: &mut dyn FnMut(&mut Settings),
    ) -> Result<Arc<Settings>, SettingsLocked>;

    /// Be told of every change, on the thread that made it.
    fn subscribe(&self, listener: Listener);

    /// Be told when a change could not be written to the file (on the writer's thread).
    fn subscribe_write_failed(&self, listener: FailureListener);

    /// Writes what is pending and stops the writer; called once, at shutdown.
    fn close(&self);
}
