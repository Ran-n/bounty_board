/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:06.806309
+ Revised: 	2026/12/21 14:16:46.232377
*/

//! The three sources a check reads at once: the store events, the product list and the event list. Each source
//! has already stored what it read when it answers, so one source's bug must not drop the others' alerts.

use super::{CheckSite, CheckWork, TARGET};
use crate::bug::Bug;
use crate::problem::Problem;
use crate::source_update::SourceUpdate;
use bounty_board_core::events::EventPage;
use bounty_board_core::failures::{Source, SourceError};
use bounty_board_core::fan_out::{Failure, Plan, fan_out_all};
use bounty_board_core::store::{StoreError, UnitOfWorkFactory};

/// Why the event list gave no pages.
#[derive(Debug)]
pub(super) enum SiteFailure {
    Source(SourceError),
    Bug(Bug),
}

/// What reading the event list gave.
pub(super) enum PagesRead {
    Read(Vec<EventPage>),
    Failed(SiteFailure),
}

/// What the three sources gave.
pub(super) struct SourcesRead {
    pub stores: SourceUpdate,
    pub products: SourceUpdate,
    pub pages: PagesRead,
}

/// What went wrong reading the store events and the product list, each none when nothing did.
#[derive(Debug, Clone, Default)]
pub(super) struct Problems {
    pub stores: Option<Problem>,
    pub products: Option<Problem>,
}

impl Problems {
    /// Both in words, in that order, leaving out the missing ones.
    pub fn both(&self) -> Vec<String> {
        [&self.stores, &self.products]
            .into_iter()
            .flatten()
            .map(Problem::worded)
            .collect()
    }
}

/// One of the three reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Job {
    Stores,
    Products,
    Pages,
}

/// What one read gave: the event list's pages, or a source's update (the other part left empty).
struct Answer {
    update: SourceUpdate,
    pages: Result<Vec<EventPage>, SourceError>,
}

impl Answer {
    fn update(update: SourceUpdate) -> Self {
        Self {
            update,
            pages: Ok(Vec::new()),
        }
    }
}

impl<F> CheckSite<F>
where
    F: UnitOfWorkFactory,
    F::Work: CheckWork,
{
    /// Reads the three sources at once.
    pub(super) fn read_sources(&self) -> SourcesRead {
        let jobs = vec![Job::Stores, Job::Products, Job::Pages];
        let work = |job: &Job| -> Result<Answer, StoreError> {
            Ok(match job {
                Job::Stores => Answer::update(self.parts.stores.update()?),
                Job::Products => Answer::update(self.parts.products.update()?),
                Job::Pages => Answer {
                    update: SourceUpdate::default(),
                    pages: self.parts.source.fetch_event_pages(),
                },
            })
        };
        let mut read = SourcesRead {
            stores: SourceUpdate::default(),
            products: SourceUpdate::default(),
            pages: PagesRead::Read(Vec::new()),
        };
        for outcome in fan_out_all(jobs, work, &Plan::new(3, "site-check")) {
            let (stores, products) = ("failure.store_events", "failure.products");
            match outcome.item {
                Job::Stores => {
                    read.stores = self.or_failed(outcome.result, stores, Source::TcgPlus)
                }
                Job::Products => {
                    read.products = self.or_failed(outcome.result, products, Source::OfficialSite);
                }
                Job::Pages => read.pages = pages_read(outcome.result),
            }
        }
        read
    }

    /// The source's update; when reading it failed on the database or a bug, an empty one that says so (the
    /// failure logged). A source's own failure is handled inside it, so anything reaching here is unexpected.
    fn or_failed(
        &self,
        result: Result<Answer, Failure<StoreError>>,
        key: &'static str,
        source: Source,
    ) -> SourceUpdate {
        let failure = match result {
            Ok(answer) => return answer.update,
            Err(Failure::Error(error)) => Problem::new(error, source),
            Err(Failure::Bug(bug)) => Problem::new(Bug(bug), source),
        };
        tracing::error!(target: TARGET, "{key} failed: {failure}");
        SourceUpdate::problem(failure.within(key).in_words_of(self.translator))
    }
}

fn pages_read(result: Result<Answer, Failure<StoreError>>) -> PagesRead {
    match result {
        Ok(Answer {
            pages: Ok(pages), ..
        }) => PagesRead::Read(pages),
        Ok(Answer {
            pages: Err(error), ..
        }) => PagesRead::Failed(SiteFailure::Source(error)),
        Err(Failure::Error(error)) => PagesRead::Failed(SiteFailure::Bug(Bug(error.to_string()))),
        Err(Failure::Bug(bug)) => PagesRead::Failed(SiteFailure::Bug(Bug(bug))),
    }
}
