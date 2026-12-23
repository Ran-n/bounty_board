/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:09.945660
+ Revised: 	2026/12/23 08:43:47.877168
*/

//! What the window says of updates and what it offers to do (`ui/views/settings/updates.py`): the header's notice and
//! the Updates section of Settings say the same because both ask here.

use crate::{
    checker::UpdateStatus,
    install::{FailedUpdate, InstallPhase, InstallState},
    ports::UpdateProblem,
    release::Release,
    wording::problem_text_in,
};
use bounty_board_core::{
    failures::{Source, failure_text_in},
    words::Words,
};
use bounty_board_i18n::{Translator, Value};
use jiff::{Timestamp, tz::TimeZone};
use std::path::Path;

/// How something is said: its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Quiet,
    /// A version to install.
    News,
    Wrong,
}

/// What can be done about an update, here and now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Install,
    /// Put the downloaded version in place and start it.
    Restart,
    /// It is being prepared: nothing but to wait.
    Wait,
}

/// The section's main button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Primary {
    pub label: String,
    pub action: Action,
}

/// What the header says of a new version, and what a click on it does; nothing to do there opens Settings instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderNotice {
    pub label: String,
    pub action: Option<Action>,
}

/// Whether the version offered can be installed from inside the app (`UpdateInstall::offers`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Installing {
    Possible,
    /// A build from source, or a release without a signed build.
    Impossible,
}

impl From<bool> for Installing {
    fn from(offers: bool) -> Self {
        if offers {
            Self::Possible
        } else {
            Self::Impossible
        }
    }
}

/// The updates' words in one language.
pub struct UpdateWords<'a> {
    translator: &'a Translator,
}

/// The words in the language in use.
pub fn words() -> UpdateWords<'static> {
    UpdateWords::new(bounty_board_i18n::shared())
}

/// What an install that failed is to be told with: one the user's own quitting stopped is nothing to tell.
fn told_problem(state: &InstallState) -> Option<UpdateProblem> {
    let problem = state.problem.unwrap_or(UpdateProblem::Copy);
    let told = state.phase == InstallPhase::Failed && problem != UpdateProblem::Cancelled;
    told.then_some(problem)
}

impl<'a> UpdateWords<'a> {
    pub fn new(translator: &'a Translator) -> Self {
        Self { translator }
    }

    fn with(&self, key: &str, values: &[Value<'_>]) -> String {
        self.translator.t(key, values)
    }

    fn version(&self, key: &str, release: &Release) -> String {
        self.with(key, &[("version", &release.version)])
    }

    /// What the last check found, `now` being the time; `running` is the version in use.
    pub fn result(&self, status: &UpdateStatus, running: &str, now: Timestamp) -> (String, Tone) {
        if status.checking {
            return (self.with("settings.updates.checking", &[]), Tone::Quiet);
        }
        if let Some(error) = &status.error {
            let why = failure_text_in(self.translator, error, Source::Releases);
            let text = self.with("settings.updates.failed", &[("error", &why)]);
            return (text, Tone::Wrong);
        }
        if let Some(offered) = &status.offered {
            return (self.version("settings.updates.out", offered), Tone::News);
        }
        (self.nothing_to_offer(status, running, now), Tone::Quiet)
    }

    fn nothing_to_offer(&self, status: &UpdateStatus, running: &str, now: Timestamp) -> String {
        if let Some(release) = &status.no_build {
            return self.version("settings.updates.no_build", release);
        }
        if let Some(latest) = status.latest.as_ref().filter(|_| status.skipped()) {
            return self.version("settings.updates.out_skipped", latest);
        }
        let Some(checked) = status.checked_at else {
            return self.with("settings.updates.not_checked", &[]);
        };
        let ago = Words::new(self.translator, TimeZone::system()).relative_time(checked, now);
        let values: [Value<'_>; 2] = [("version", &running), ("ago", &ago)];
        self.with("settings.updates.up_to_date", &values)
    }

    /// How far the preparation under way is, under `settings.updates` for the section (which names the version) or
    /// `shell` for the header.
    fn preparing(&self, state: &InstallState, group: &str) -> String {
        let (key, percent, mb) = match state.percent() {
            Some(percent) => ("downloading", percent, 0),
            None => ("downloading_mb", 0, state.megabytes()),
        };
        let values: [Value<'_>; 3] = [
            ("version", &state.version),
            ("percent", &percent),
            ("mb", &mb),
        ];
        self.with(&format!("{group}{key}"), &values)
    }

    /// The main button, when there is something to install: Install, how far it is, or Restart to update.
    pub fn primary(
        &self,
        state: &InstallState,
        offered: Option<&Release>,
        installing: Installing,
    ) -> Option<Primary> {
        let (label, action) = match state.phase {
            InstallPhase::Ready => (self.with("settings.updates.restart", &[]), Action::Restart),
            InstallPhase::CheckingFolder => {
                let values: [Value<'_>; 1] = [("version", &state.version)];
                (
                    self.with("settings.updates.preparing", &values),
                    Action::Wait,
                )
            }
            InstallPhase::Downloading => (self.preparing(state, "settings.updates."), Action::Wait),
            InstallPhase::Idle | InstallPhase::Failed => {
                let offered = offered.filter(|_| installing == Installing::Possible)?;
                (
                    self.version("settings.updates.install", offered),
                    Action::Install,
                )
            }
        };
        Some(Primary { label, action })
    }

    /// The line under the button: that it is downloaded, or why it couldn't be installed.
    pub fn install_line(&self, state: &InstallState) -> Option<(String, Tone)> {
        if state.phase == InstallPhase::Ready {
            let text = self.with("settings.updates.ready", &[("version", &state.version)]);
            return Some((text, Tone::Quiet));
        }
        self.failure(state).map(|text| (text, Tone::Wrong))
    }

    /// Why preparing or installing failed, when it did and is to be told.
    pub fn failure(&self, state: &InstallState) -> Option<String> {
        let problem = told_problem(state)?;
        let folder = state.path.as_deref().unwrap_or(Path::new("?"));
        let why = problem_text_in(self.translator, problem, Some(folder));
        let values: [Value<'_>; 2] = [("version", &state.version), ("error", &why)];
        Some(self.with("settings.updates.install_failed", &values))
    }

    /// What the header says now, if anything.
    pub fn header(
        &self,
        state: &InstallState,
        offered: Option<&Release>,
        installing: Installing,
    ) -> Option<HeaderNotice> {
        let (label, action) = match state.phase {
            InstallPhase::Ready => (
                self.with("shell.update_restart", &[]),
                Some(Action::Restart),
            ),
            InstallPhase::CheckingFolder | InstallPhase::Downloading => {
                (self.preparing(state, "shell.update_"), Some(Action::Wait))
            }
            InstallPhase::Idle if installing == Installing::Possible => {
                let label = self.version("shell.update_install", offered?);
                (label, Some(Action::Install))
            }
            // A failed install opens Settings, which says why.
            InstallPhase::Idle | InstallPhase::Failed => {
                (self.version("shell.update_out", offered?), None)
            }
        };
        Some(HeaderNotice { label, action })
    }

    /// The first start after an update.
    pub fn updated(&self, running: &str) -> String {
        self.with("settings.updates.updated", &[("version", &running)])
    }

    /// The start after an update that couldn't finish: the 0.x helper's, or a setup that stopped part-way (whose
    /// detail is its log, named for the user).
    pub fn failed_update(&self, failed: &FailedUpdate) -> String {
        let shown = if failed.problem == UpdateProblem::Setup {
            Path::new(&failed.detail)
        } else {
            Path::new("?")
        };
        let why = problem_text_in(self.translator, failed.problem, Some(shown));
        let values: [Value<'_>; 2] = [("version", &failed.version), ("error", &why)];
        self.with("settings.updates.failed_install", &values)
    }
}
