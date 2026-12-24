/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:59:25.695316
+ Revised: 	2026/12/24 19:21:29.089116
*/

//! What can be done about a new version, shared by the header's notice and the Updates section so that both always say
//! and do the same: install it, cancel its download, restart to update, and why that failed.

use bounty_board_i18n::t;
use bounty_board_ui_shared::{
    background::{self, Job, JobError},
    messages,
};
use bounty_board_update::{
    Action, FailedUpdate, HeaderNotice, InstallPhase, InstallState, Installing, Primary,
    UpdateChecker, UpdateInstall, UpdateProblem, UpdateStatus, notice::words,
};
use gpui::{App, Context};
use std::{convert::Infallible, rc::Rc, sync::Arc};

const TARGET: &str = "bounty_board::update";
const RESTART_THREAD: &str = "bounty-board-update-restart";
const LAST_RESULT_THREAD: &str = "bounty-board-update-result";

/// Quits the app the clean way; whether it could.
pub type Quit = Rc<dyn Fn(&mut App) -> bool>;

pub struct UpdateActions {
    updates: Arc<UpdateChecker>,
    installs: UpdateInstall,
    quit: Quit,
    /// The failure told last, so drawing it again doesn't tell it again.
    told: Option<InstallState>,
    /// The new version is being put in place.
    restarting: bool,
}

impl UpdateActions {
    /// `quit` quits the app, once the new version was started: it waits for this one to end.
    pub fn new(
        updates: Arc<UpdateChecker>,
        installs: UpdateInstall,
        quit: Quit,
        cx: &mut Context<Self>,
    ) -> Self {
        listen(&installs, cx);
        Self {
            updates,
            installs,
            quit,
            told: None,
            restarting: false,
        }
    }

    pub fn status(&self) -> UpdateStatus {
        self.updates.status()
    }

    pub(crate) fn checker(&self) -> &Arc<UpdateChecker> {
        &self.updates
    }

    pub(crate) fn state(&self) -> InstallState {
        self.installs.state()
    }

    /// A build from source: it is never updated from inside the app, so nothing about new versions is offered.
    pub fn is_source_build(&self) -> bool {
        !self.installs.supported()
    }

    fn installing(&self, status: &UpdateStatus) -> Installing {
        self.installs.offers(status.offered.as_ref()).into()
    }

    /// What the header says now, if anything: never anything in a build from source.
    pub fn header(&self) -> Option<HeaderNotice> {
        if self.is_source_build() {
            return None;
        }
        let status = self.status();
        let notice = words().header(
            &self.state(),
            status.offered.as_ref(),
            self.installing(&status),
        )?;
        Some(self.waiting(notice))
    }

    /// While the new version is put in place there is nothing to click.
    fn waiting(&self, mut notice: HeaderNotice) -> HeaderNotice {
        if self.restarting {
            notice.action = Some(Action::Wait);
        }
        notice
    }

    /// The section's main button, when there is something to install.
    pub(crate) fn primary(&self) -> Option<Primary> {
        let status = self.status();
        let offered = status.offered.as_ref();
        let mut primary = words().primary(&self.state(), offered, self.installing(&status))?;
        if self.restarting {
            primary.action = Action::Wait;
        }
        Some(primary)
    }

    /// The header's notice was clicked: do what it offers. `false` when it only tells of a version, and Settings is to
    /// open: for its release notes, or for why an install failed.
    pub fn act_from_header(&mut self, cx: &mut Context<Self>) -> bool {
        let action = self.header().and_then(|notice| notice.action);
        if let Some(action) = action {
            self.act(action, cx);
        }
        action.is_some()
    }

    pub(crate) fn act(&mut self, action: Action, cx: &mut Context<Self>) {
        match action {
            Action::Install => self.install(cx),
            Action::Restart => self.restart(cx),
            Action::Wait => {}
        }
    }

    /// Download the version offered, and check it.
    pub fn install(&mut self, cx: &mut Context<Self>) {
        let Some(offered) = self.status().offered else {
            tracing::warn!(target: TARGET, "install asked with no version offered");
            return;
        };
        tracing::info!(target: TARGET, "install of {} requested", offered.version);
        self.told = None;
        self.installs.install(&offered);
        self.look_again(cx);
    }

    /// Whether Cancel is offered: while the new version is downloaded (or its folder checked first), not once it is
    /// being put in place.
    pub fn cancellable(&self) -> bool {
        !self.restarting && self.state().busy()
    }

    /// Stop the download under way; Install is offered again.
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        tracing::info!(target: TARGET, "cancel of the update download requested");
        if self.installs.cancel() {
            self.told = None;
        }
        self.look_again(cx);
    }

    /// Put the downloaded version in place and start it, then quit: the new version waits for this one to end. Moving
    /// the files is not for the window's thread.
    pub fn restart(&mut self, cx: &mut Context<Self>) {
        if self.restarting {
            return;
        }
        tracing::info!(target: TARGET, "restart to update requested");
        self.restarting = true;
        self.told = None;
        cx.notify();
        let installs = self.installs.clone();
        background::run(
            Job::new(RESTART_THREAD).label("restarting to update"),
            cx,
            move || Ok::<_, Infallible>(installs.restart(&mut || true)),
            Self::restarted,
        );
    }

    fn restarted(&mut self, done: Result<bool, JobError<Infallible>>, cx: &mut Context<Self>) {
        self.restarting = false;
        match done {
            Ok(true) => {
                let quit = Rc::clone(&self.quit);
                // Quitting asks every view for what it has to save: this one among them, if it was still at work.
                cx.defer(move |cx| {
                    if !quit(cx) {
                        tracing::error!(target: TARGET, "the app could not be quit for the update: the new version waits for it to end");
                    }
                });
            }
            Ok(false) => {}
            Err(_) => messages::error(t("failure.bug"), cx),
        }
        self.look_again(cx);
    }

    /// Something about a new version may have changed (a check ended, the install went on): draw it again, and say why
    /// an install failed, as it may have been started from the header, far from the line of Settings that also says it.
    pub fn look_again(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let state = self.state();
        let failure = words().failure(&state);
        if state.phase != InstallPhase::Failed {
            self.told = None;
        } else if self.told.as_ref() != Some(&state) {
            self.told = Some(state);
            if let Some(text) = failure {
                messages::error(text, cx);
            }
        }
    }

    /// At start: that the app was updated (from `updated_from`), or why the last update failed; then delete what
    /// earlier ones left, in the background. The record of a failed update is a file, read (and deleted) off the
    /// window's thread. A setup that stopped part-way still opens the app with the version it was replacing, so its
    /// failure is told instead of the update; the 0.x helper's record is read after an update too, which says that.
    pub fn announce_update(&self, updated_from: Option<&str>, cx: &mut Context<Self>) {
        let updated_from = updated_from.map(str::to_owned);
        let installs = self.installs.clone();
        background::run(
            Job::new(LAST_RESULT_THREAD).label("reading how the last update went"),
            cx,
            move || {
                let updated_from = updated_from.or_else(|| installs.updated_by_setup());
                Ok::<_, Infallible>((installs.last_result(), updated_from))
            },
            Self::announced,
        );
    }

    fn announced(
        &mut self,
        read: Result<(Option<FailedUpdate>, Option<String>), JobError<Infallible>>,
        cx: &mut Context<Self>,
    ) {
        let running = self.updates.current_version();
        match read {
            Ok((Some(failed), _)) if failed.problem == UpdateProblem::Setup => {
                messages::error(words().failed_update(&failed), cx);
            }
            Ok((_, Some(before))) => {
                tracing::info!(target: TARGET, "updated from {before} to {running}");
                messages::show(words().updated(running), cx);
            }
            Ok((Some(failed), None)) => messages::error(words().failed_update(&failed), cx),
            Ok((None, None)) => {}
            Err(_) => messages::error(t("failure.bug"), cx),
        }
        if let Err(error) = self.installs.clean_up() {
            tracing::error!(target: TARGET, "could not start deleting what earlier updates left: {error}");
        }
    }
}

#[cfg(feature = "test-driver")]
impl UpdateActions {
    pub(crate) fn is_restarting(&self) -> bool {
        self.restarting
    }
}

/// Hear of the download's progress, which comes from its own thread.
fn listen(installs: &UpdateInstall, cx: &mut Context<UpdateActions>) {
    let (sender, changes) = async_channel::bounded(1);
    installs.subscribe(move || {
        if matches!(sender.try_send(()), Err(error) if error.is_closed()) {
            tracing::debug!(target: TARGET, "the window is gone; nobody is told of the update");
        }
    });
    cx.spawn(async move |actions, cx| {
        while changes.recv().await.is_ok() {
            if actions.update(cx, UpdateActions::look_again).is_err() {
                return; // the window is gone
            }
        }
    })
    .detach();
}
