/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:53:28.974274
+ Revised: 	2026/12/23 15:00:12.898789
*/

//! Data a newer version wrote (`OpenError::TooNew`): the use cases can't be built, but the app can still be updated
//! (the in-app updater standard). The release feeds are asked at once, whatever the automatic switch says and
//! whichever version was skipped; a newer release with a signed build is offered in a Yes/No box that keeps the
//! newer-data message in view, then downloaded, checked and put in place as Install and Restart to update do in the
//! window ([`UpdateInstall`]), and the start quits so the new version can open. The download runs on the updater's own
//! thread while Windows' progress dialog shows how far it is, with Cancel; a quit asked meanwhile (Ctrl+C, the console
//! closed, a sign-out) stops it, and the start ends quietly. When nothing can be offered (the feeds can't be reached,
//! nothing newer, no build for this system, a build from source), the start ends with the newer-data box as before.

mod offered;
mod progress;
mod question;

pub use progress::{Progress, Shown, WindowsProgress};
pub use question::{Question, WindowsQuestion};

use crate::composition::Updater;
use bounty_board_i18n::Value;
use bounty_board_update::{
    InstallPhase, Installing, Release, UpdateProblem, UpdateWords, problem_text, update_to_offer,
    version_or_none,
};
use std::time::Duration;

const TARGET: &str = "bounty_board::startup";
/// How often the start looks at the download, the dialog's Cancel and the quit path while it waits.
pub const POLL: Duration = Duration::from_millis(100);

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
    /// The person pressed Cancel on the download's progress: as a No, the download deleted.
    Cancelled,
    /// A quit was asked while it downloaded (Ctrl+C, the console closed, a sign-out): the download stopped, and the
    /// quit is still on the quit path for the start to end on.
    Stopped,
}

/// How a download ended.
enum Downloaded {
    Ready,
    Failed,
    Cancelled,
    Stopped,
}

/// What the offer is made with: the updater, the box it asks in, `newer`, the newer-data message the question keeps in
/// view, where the download's progress shows, and `quitting`, whether a quit was asked meanwhile.
pub struct Offering<'a> {
    pub updater: &'a Updater,
    pub question: &'a dyn Question,
    pub newer: &'a str,
    pub progress: &'a dyn Progress,
    pub quitting: &'a dyn Fn() -> bool,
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
        let told = self
            .last_failure()
            .map_or_else(String::new, |why| why + "\n\n");
        match self
            .question
            .ask(&format!("{told}{}\n\n{asked}", self.newer))
        {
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

    /// Why the update started at an earlier start didn't finish, translated: no window opens on newer data to say it, and
    /// the same question again without it would look as if Yes did nothing. Read once, as the window does.
    fn last_failure(&self) -> Option<String> {
        let failed = self.updater.installs.last_result()?;
        Some(UpdateWords::new(bounty_board_i18n::shared()).failed_update(&failed))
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
        let downloaded = if ready {
            Downloaded::Ready
        } else {
            self.download(release)
        };
        match downloaded {
            Downloaded::Cancelled => return Offer::Cancelled,
            Downloaded::Stopped => return Offer::Stopped,
            Downloaded::Ready | Downloaded::Failed => {}
        }
        if (self.quitting)() {
            tracing::info!(target: TARGET, "a quit was asked: version {} is not started (offered again at the next start)", release.version);
            return Offer::Stopped;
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

    /// Downloads and checks `release` on the updater's thread, its progress shown, until it ends, Cancel is pressed or
    /// a quit is asked.
    fn download(&self, release: &Release) -> Downloaded {
        let installs = &self.updater.installs;
        let shown = self
            .progress
            .show(crate::failure::TITLE)
            .inspect_err(|error| {
                tracing::warn!(target: TARGET, "the download's progress can't be shown ({error}): it runs without it");
            })
            .ok();
        installs.install(release);
        let words = UpdateWords::new(bounty_board_i18n::shared());
        loop {
            let state = installs.state();
            if !state.busy() {
                installs.join();
                return match installs.state().phase {
                    InstallPhase::Ready => Downloaded::Ready,
                    _ => Downloaded::Failed,
                };
            }
            if (self.quitting)() {
                tracing::info!(target: TARGET, "a quit was asked while version {} downloaded: stopping it", release.version);
                installs.stop();
                return Downloaded::Stopped;
            }
            if let Some(shown) = &shown {
                if shown.cancelled() {
                    tracing::info!(target: TARGET, "the download of version {} was cancelled from its progress", release.version);
                    installs.cancel();
                    installs.join();
                    return Downloaded::Cancelled;
                }
                if let Some(primary) = words.primary(&state, None, Installing::Possible) {
                    shown.set(&primary.label, state.done, state.total.unwrap_or(0));
                }
            }
            std::thread::sleep(POLL);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
