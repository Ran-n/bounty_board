/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:17.422465
+ Revised: 	2026/12/20 17:50:18.224110
*/

//! A store event's full TCG+ page inside its card, unfolding in two steps: "Details" (players in, where the event
//! stands, the facts that decide whether to go) and, inside it, "More details" (everything else TCG+ shows).
//!
//! It is read from TCG+ on a thread of its own when opened ([`StoreEventPages`] keeps it a few minutes), with "Refresh"
//! to read it again. Which events have their details open, and how far, is remembered between runs
//! (`view.stores.open_details`, `more_details`). Every card that can still be entered shows how many players are in
//! without opening anything: its page is read when the card is shown, through the same pages and the same gate.
//!
//! [`StoreEventPages`]: bounty_board_stores::StoreEventPages

use super::{Services, listed};
use crate::{
    background::{self, Job, JobError},
    settings,
};
use bounty_board_check::StoreEventView;
use bounty_board_core::{enlarged::EnlargedPicture, failures::SourceError};
use bounty_board_settings::{Settings, view_state::StoreFilters};
use bounty_board_stores::{PageReads, ReadProblem, StoreEventDetails, open_details};
use gpui::Context;
use jiff::Timestamp;
use std::sync::Arc;

const READ_THREAD: &str = "bounty-board-store-event";

/// What is known of the store events' pages, for one tab.
pub struct EventDetails {
    pub(super) services: Services,
    pub(super) reads: PageReads,
    /// The banner enlarged in place, if one is, by its event.
    pub(super) banner: EnlargedPicture<i64>,
}

/// Whether what was read a few minutes ago will do.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reading {
    Recent,
    Fresh,
}

impl EventDetails {
    pub fn new(services: Services, _: &mut Context<Self>) -> Self {
        Self {
            services,
            reads: PageReads::default(),
            banner: EnlargedPicture::default(),
        }
    }

    pub fn is_open(&self, event_id: i64) -> bool {
        open_details::is_open(&self.services.settings.current().view.stores, event_id)
    }

    /// Whether the second step is open too.
    pub fn shows_more(&self, event_id: i64) -> bool {
        open_details::shows_more(&self.services.settings.current().view.stores, event_id)
    }

    /// Start reading the open events' details that haven't been read (left open in the last run). The tab calls it for
    /// the events it shows, whenever it has read them.
    pub fn load_open(&mut self, event_ids: impl IntoIterator<Item = i64>, cx: &mut Context<Self>) {
        let open = self
            .services
            .settings
            .current()
            .view
            .stores
            .open_details
            .clone();
        for id in event_ids.into_iter().filter(|id| open.contains(id)) {
            if self.reads.details_due(id, self.count(id).as_ref()) {
                self.load(id, Reading::Recent, cx);
            }
        }
    }

    /// Start reading the page of every event shown that can still be entered, for its players-in count, unless it was
    /// read, or failed to be, a short while ago.
    pub fn load_counts<'a>(
        &mut self,
        views: impl IntoIterator<Item = &'a StoreEventView>,
        now: Timestamp,
        cx: &mut Context<Self>,
    ) {
        for view in views {
            let last = self.count(view.event.id);
            if self.reads.count_due(&listed(view, now), last.as_ref()) {
                self.load(view.event.id, Reading::Recent, cx);
            }
        }
    }

    /// The event's page as last read; `None` until it is.
    pub fn count(&self, event_id: i64) -> Option<StoreEventDetails> {
        self.services.pages.last_read(event_id)
    }

    /// Why the last read of the event's page failed; `None` unless it did.
    pub fn problem(&self, event_id: i64) -> Option<&ReadProblem> {
        self.reads.problem(event_id)
    }

    // ------------------------------------------------------------- what is clicked

    /// Open the first step, or close the details altogether.
    pub fn toggle(&mut self, event_id: i64, cx: &mut Context<Self>) {
        let opening = !self.is_open(event_id);
        let change = if opening {
            open_details::open
        } else {
            open_details::close
        };
        self.remember((event_id, change), cx);
        if opening && self.is_open(event_id) {
            self.load(event_id, Reading::Recent, cx);
        }
    }

    /// Open or close the second step.
    pub(super) fn toggle_more(&mut self, event_id: i64, cx: &mut Context<Self>) {
        let change = if self.shows_more(event_id) {
            open_details::hide_more
        } else {
            open_details::show_more
        };
        self.remember((event_id, change), cx);
    }

    /// Save what is open; a refusal is told, and nothing opens or closes.
    fn remember(
        &mut self,
        (event_id, change): (i64, fn(&mut StoreFilters, i64)),
        cx: &mut Context<Self>,
    ) {
        let settings = Arc::clone(&self.services.settings);
        let change = |all: &mut Settings| change(&mut all.view.stores, event_id);
        let _told_already = settings::save(&*settings, change, cx);
        cx.notify();
    }

    /// Read the event from TCG+ now, whatever was read before.
    pub(super) fn refresh(&mut self, event_id: i64, cx: &mut Context<Self>) {
        if !self.reads.is_reading(event_id) {
            self.load(event_id, Reading::Fresh, cx);
        }
    }

    fn load(&mut self, event_id: i64, reading: Reading, cx: &mut Context<Self>) {
        self.reads.begin(event_id);
        cx.notify();
        let pages = Arc::clone(&self.services.pages);
        let job = Job::new(READ_THREAD)
            .label(format!("details of TCG+ event {event_id}"))
            .gate(&self.services.reading);
        let read = move || match reading {
            Reading::Recent => pages.read(event_id).map(drop),
            Reading::Fresh => pages.read_fresh(event_id).map(drop),
        };
        background::run(job, cx, read, move |this, read, cx| {
            this.ended(event_id, read, cx);
        });
    }

    /// The event was read, or its card says why not instead of reading for ever.
    fn ended(
        &mut self,
        event_id: i64,
        read: Result<(), JobError<SourceError>>,
        cx: &mut Context<Self>,
    ) {
        let read = read.map_err(|error| match error {
            JobError::Expected(error) => ReadProblem::Source(error),
            JobError::Bug => ReadProblem::Bug,
        });
        self.reads.end(event_id, read, self.services.clock.now());
        cx.notify();
    }
}
