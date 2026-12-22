/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:53:28.974274
+ Revised: 	2026/12/22 18:28:16.684262
*/

//! Data a newer version wrote (`OpenError::TooNew`): the use cases can't be built, but the app can still be updated
//! (the in-app updater standard). The release feeds are asked at once, whatever the automatic switch says and
//! whichever version was skipped; a newer release with a signed build is offered in a Yes/No box that keeps the
//! newer-data message in view, then downloaded, checked and put in place as Install and Restart to update do in the
//! window ([`UpdateInstall`]), and the start quits so the new version can open. When nothing can be offered (the
//! feeds can't be reached, nothing newer, no build for this system, a build from source), the start ends with the
//! newer-data box as before.

mod question;

pub use question::{Question, WindowsQuestion};

use super::{Real, build_failed, pc};
use crate::{
    composition::{self, BuildError, Services, Updater},
    failure::{self, Failure},
    paths::DataFolder,
};
use bounty_board_database::OpenError;
use bounty_board_i18n::Value;
use bounty_board_update::{
    InstallPhase, Release, UpdateProblem, UpdateWords, problem_text, update_to_offer,
    version_or_none,
};

const TARGET: &str = "bounty_board::startup";

/// How the offer ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    /// Nothing could be offered: the newer-data box is still to be shown.
    None,
    /// The person said no: they have read the newer-data message in the question.
    Declined,
    /// The update couldn't be installed, for the reason given (translated).
    Failed(String),
    /// The new version was put in place and started; it waits for this run to end.
    Restarting,
}

/// What the offer is made with: the updater, the box it asks in, and `newer`, the newer-data message the question
/// keeps in view.
pub struct Offering<'a> {
    pub updater: &'a Updater,
    pub question: &'a dyn Question,
    pub newer: &'a str,
}

impl Offering<'_> {
    /// Check now, offer what is out, and install it when the person says yes; `quit` ends the run for the update.
    pub fn run(&self, quit: &mut dyn FnMut() -> bool) -> Offer {
        tracing::info!(target: TARGET, "the data is a newer version's: checking for a new version now, whatever the automatic check and a skipped version say");
        let Some(release) = self.newer_release() else {
            return Offer::None;
        };
        let version = release.version.to_string();
        let asked =
            bounty_board_i18n::t_with("startup.database_newer_update", &[("version", &version)]);
        match self.question.ask(&format!("{}\n\n{asked}", self.newer)) {
            Ok(true) => self.install(&release, quit),
            Ok(false) => {
                tracing::info!(target: TARGET, "the update to {version} was declined");
                Offer::Declined
            }
            Err(error) => {
                tracing::error!(target: TARGET, "the update to {version} could not be offered ({error})");
                Offer::None
            }
        }
    }

    /// The release the feeds name when it is newer and has a signed build this copy can install; the skipped version
    /// counts for nothing. A build from source installs nothing, so it never asks the feeds.
    fn newer_release(&self) -> Option<Release> {
        if !self.updater.installs.supported() {
            tracing::info!(target: TARGET, "a build from source installs no update: the feeds are not asked");
            return None;
        }
        let checker = &self.updater.checker;
        let status = checker.check();
        let latest = status.latest?;
        let current = version_or_none(checker.current_version());
        let offered = update_to_offer(current.as_ref(), &latest, "")?;
        if !self.updater.installs.offers(Some(offered)) {
            tracing::info!(target: TARGET, "version {} can't be installed from inside this copy: not offered", offered.version);
            return None;
        }
        Some(latest)
    }

    /// Download and check `release`, then put it in place and quit; a failure says why.
    fn install(&self, release: &Release, quit: &mut dyn FnMut() -> bool) -> Offer {
        let installs = &self.updater.installs;
        let state = installs.state();
        let ready =
            state.phase == InstallPhase::Ready && state.version == release.version.to_string();
        if !ready {
            installs.prepare(release);
        }
        if installs.restart(quit) {
            return Offer::Restarting;
        }
        let state = installs.state();
        let told = UpdateWords::new(bounty_board_i18n::shared())
            .failure(&state)
            .unwrap_or_else(|| {
                let why = problem_text(UpdateProblem::Unexpected, None);
                let values: [Value<'_>; 2] = [("version", &state.version), ("error", &why)];
                bounty_board_i18n::t_with("settings.updates.install_failed", &values)
            });
        Offer::Failed(told)
    }
}

impl Real {
    /// A person's use cases that couldn't be built for `error`. Data a newer version wrote first offers that version
    /// (this module) when a box can ask; `None` when the run then ends for the update, or because the person said no.
    pub(super) fn unbuilt(
        &self,
        data: &DataFolder,
        error: &BuildError,
    ) -> Result<Option<Services>, Failure> {
        let failure = build_failed(error, &pc::system_tag());
        let newer = matches!(error, BuildError::Database(OpenError::TooNew { .. }));
        let (true, failure::Reading::Unread, Some(told)) = (newer, self.reading, &failure.told)
        else {
            return Err(failure);
        };
        let Some(updater) = self.updater(data) else {
            return Err(failure);
        };
        let offering = Offering {
            updater: &updater,
            question: &*self.question,
            newer: told,
        };
        let quit = |reason| {
            self.quit
                .as_ref()
                .is_some_and(|quit| quit.try_send(reason).is_ok())
        };
        match offering.run(&mut || quit("an update to the version that wrote the data")) {
            Offer::None => Err(failure),
            Offer::Declined => {
                quit("the update to the version that wrote the data, declined");
                Ok(None)
            }
            Offer::Failed(told) => Err(Failure {
                reason: format!(
                    "{}; the update to a version that can read it failed",
                    failure.reason
                ),
                told: Some(told),
            }),
            Offer::Restarting => Ok(None),
        }
    }

    /// The updater the newer-data offer is made with: the tests', else one on the start's reach (none off Windows).
    fn updater(&self, data: &DataFolder) -> Option<Updater> {
        if let Some(updater) = &self.updater {
            return Some(updater.clone());
        }
        let reach = self.reach()?;
        composition::updater_on(data, &reach)
            .inspect_err(
                |error| tracing::error!(target: TARGET, "no update can be offered: {error}"),
            )
            .ok()
    }
}

#[cfg(test)]
pub(crate) mod tests;
