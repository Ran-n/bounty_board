/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 20:18:12.999409
+ Revised: 	2026/12/22 20:18:12.999409
*/

//! The start's side of the newer-data offer: when a build that failed is answered with it, how the start then ends,
//! and what stops its download at shutdown.

use super::{Offer, Offering, TARGET};
use crate::{
    composition::{self, BuildError, Services, Updater},
    failure::{self, Failure},
    paths::DataFolder,
    start::real::{Real, build_failed, pc},
};
use bounty_board_database::OpenError;

impl Real {
    /// A person's use cases that couldn't be built for `error`. Data a newer version wrote first offers that version
    /// (this module) when a box can ask; `None` when the run then ends for the update, or because the person said no.
    pub(in crate::start::real) fn unbuilt(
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
        self.stop_at_shutdown(&updater);
        let quitting = || self.quit.as_ref().is_some_and(|quit| !quit.is_empty());
        let offering = Offering {
            updater: &updater,
            question: &*self.question,
            newer: told,
            progress: &*self.progress,
            quitting: &quitting,
        };
        let quit = |reason: &'static str| {
            self.quit
                .as_ref()
                .is_some_and(|quit| quit.try_send(reason).is_ok())
        };
        let offer = offering.run(&mut || quit("an update to the version that wrote the data"));
        Self::ended(offer, failure, &quit)
    }

    /// How the start ends after `offer`: `failure` when nothing was offered, the update's own when it failed; `quit`
    /// puts a quit on the quit path.
    fn ended(
        offer: Offer,
        failure: Failure,
        quit: &dyn Fn(&'static str) -> bool,
    ) -> Result<Option<Services>, Failure> {
        match offer {
            Offer::None => Err(failure),
            Offer::Declined => {
                quit("the update to the version that wrote the data, declined");
                Ok(None)
            }
            Offer::Cancelled => {
                quit("the update to the version that wrote the data, cancelled");
                Ok(None)
            }
            Offer::Stopped => Ok(None),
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

    /// A console closed, a sign-out or a shutdown runs the shutdown steps, then Windows ends the process: the update's
    /// download stops first, its partial file deleted.
    fn stop_at_shutdown(&self, updater: &Updater) {
        if let Some(shutdown) = &self.shutdown {
            let installs = updater.installs.clone();
            shutdown.add("the update download for newer data", move || {
                installs.stop();
                Ok(())
            });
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
