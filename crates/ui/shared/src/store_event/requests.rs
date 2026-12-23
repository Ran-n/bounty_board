/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:23.632443
+ Revised: 	2026/12/20 15:29:23.632443
*/

//! What is asked of TCG+ for a player, and what its answer does.
//!
//! Entering, withdrawing and arming act on the player's own TCG+ account. One request per player and event at a time:
//! its chip takes no click until the answer is here. Requests run on a thread of their own; each failure is told in a
//! message, and the chip works again.

use super::{EntryActions, EntryAsk, TARGET, entries::Who};
use crate::{
    background::{self, Job, JobError},
    links, messages, native,
};
use bounty_board_entries::{
    Entering, EntryError, EntryOutcome, EntryResult, outcome_text, problem_text,
};
use bounty_board_i18n::t;
use gpui::Context;
use std::sync::Arc;

const REQUEST_THREAD: &str = "bounty-board-entry";
const WINDOW_THREAD: &str = "bounty-board-cancel-window";

/// What follows the answer to a request.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Then {
    Nothing,
    /// Answers were sent: they leave the screen unless they can be fixed and sent again.
    DropAnswers,
    /// A withdrawal: one TCG+ won't take is done on its page.
    OpenWindow,
}

/// A TCG+ request as the model answers it; `None` once a player is armed or disarmed.
type Answered = Result<Option<Entering>, EntryError>;

/// A request for a player: what the log calls it, and what follows.
pub(super) struct Asked {
    pub(super) who: Who,
    pub(super) label: String,
    pub(super) then: Then,
}

impl EntryActions {
    /// Do `work` for the player away from the window, the chip busy meanwhile; nothing when a request of theirs is
    /// under way. Then tell its outcome, or show the questions it handed back.
    pub(super) fn request(
        &mut self,
        asked: Asked,
        work: impl FnOnce() -> Answered + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        if !self.desk.start(asked.who.slot) {
            return;
        }
        self.lock_or_free_field(asked.who.slot, cx);
        cx.notify();
        let label = asked.label.clone();
        let job = Job::new(REQUEST_THREAD).label(label.clone());
        background::run(
            job,
            cx,
            move || judged(&label, work(), EntryError::is_expected),
            move |this, result, cx| this.answered(&asked, flat(result), cx),
        );
    }

    fn answered(&mut self, asked: &Asked, result: Answered, cx: &mut Context<Self>) {
        let (who, slot) = (&asked.who, asked.who.slot);
        self.desk.finish(slot);
        self.lock_or_free_field(slot, cx);
        match result {
            Ok(None) => {} // armed or disarmed: the chip shows it
            Ok(Some(Entering::Asks(questions))) => {
                self.desk.answer(slot, questions);
                self.show_field(slot, cx);
            }
            Ok(Some(Entering::Done(result))) => {
                self.report(who, &result, cx);
                self.follow(asked, result.outcome, cx);
            }
            Err(error) => Self::tell(&error, problem_text(&error, &who.name), cx),
        }
        cx.notify();
    }

    fn follow(&mut self, asked: &Asked, outcome: EntryOutcome, cx: &mut Context<Self>) {
        let who = &asked.who;
        match asked.then {
            Then::DropAnswers if !outcome.keeps_answers() => {
                self.desk.drop_answers(who.slot);
                self.forget_fields();
            }
            Then::OpenWindow if outcome == EntryOutcome::CancelOnSite => {
                self.cancel_in_window(who, cx);
            }
            Then::Nothing | Then::DropAnswers | Then::OpenWindow => {}
        }
    }

    /// Cancel on the event's TCG+ page, in the TCG+ window over this one; the chip waits until that window closes.
    fn cancel_in_window(&mut self, who: &Who, cx: &mut Context<Self>) {
        let slot = who.slot;
        if !self.desk.start(slot) {
            return;
        }
        let over = native::area_of(self.window, cx);
        let label = format!(
            "TCG+ cancel of player {}, event {} on the site",
            slot.player_id, slot.event_id
        );
        let (entries, event) = (Arc::clone(&self.services.entries), Arc::clone(&who.event));
        let (who, job) = (who.clone(), Job::new(WINDOW_THREAD).label(label.clone()));
        let foreseen = |error: &EntryError| error.is_expected() || is_window_error(error);
        background::run(
            job,
            cx,
            move || {
                let answer = entries.cancel_on_site(slot.player_id, &event, over);
                judged(&label, answer, foreseen)
            },
            move |this, result, cx| this.cancelled(&who, flat(result), cx),
        );
    }

    /// Tell the cancel done in the TCG+ window, or why it could not be.
    fn cancelled(
        &mut self,
        who: &Who,
        result: Result<EntryResult, EntryError>,
        cx: &mut Context<Self>,
    ) {
        self.desk.finish(who.slot);
        match result {
            Ok(result) => self.report(who, &result, cx),
            Err(error) if is_window_error(&error) => {
                Self::tell(&error, t("entry.window_failed"), cx);
                links::open(&self.services.browsers, &who.event.link(), cx);
            }
            Err(error) => Self::tell(&error, problem_text(&error, &who.name), cx),
        }
        cx.notify();
    }

    fn report(&self, who: &Who, result: &EntryResult, cx: &mut Context<Self>) {
        let text = outcome_text(result, &who.name, &who.event);
        if result.outcome.is_news() {
            messages::show(text, cx);
        } else {
            messages::error(text, cx);
        }
        if result.outcome.finishes_on_site() {
            links::open(&self.services.browsers, &who.event.link(), cx);
        }
    }

    /// A request failed: say why, and read again who is signed in when it is that the player isn't.
    fn tell(error: &EntryError, text: String, cx: &mut Context<Self>) {
        messages::error(text, cx);
        if error.is_signed_out() {
            cx.emit(EntryAsk::Reread);
        }
    }
}

fn is_window_error(error: &EntryError) -> bool {
    matches!(error, EntryError::Window(_))
}

/// What came of `what`, told apart for the log: a `foreseen` failure goes on as one (a warning), and any other is a
/// bug, logged in full here.
fn judged<T>(
    what: &str,
    result: Result<T, EntryError>,
    foreseen: impl Fn(&EntryError) -> bool,
) -> Result<Result<T, EntryError>, EntryError> {
    match result {
        Err(error) if foreseen(&error) => Err(error),
        Err(error) => {
            tracing::error!(target: TARGET, "{what} failed: {error:?}");
            Ok(Err(error))
        }
        done => Ok(done),
    }
}

/// The answer of a [`judged`] job.
fn flat<T>(result: Result<Result<T, EntryError>, JobError<EntryError>>) -> Result<T, EntryError> {
    match result {
        Ok(result) => result,
        Err(JobError::Expected(error)) => Err(error),
        Err(JobError::Bug) => Err(EntryError::Panicked("see the log".to_owned())),
    }
}
