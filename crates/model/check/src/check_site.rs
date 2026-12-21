/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:06.890315
+ Revised: 	2026/12/21 14:16:46.201864
*/

//! Use case: check the site, record what changed, and alert about it.
//!
//! The very first check sends one summary instead of one alert per event (and quietly logs the reminders that
//! summary already covers).
//!
//! Store events (Bandai TCG+) are searched in the same run, alongside the official site, so a site outage doesn't
//! hold their alerts back. The product list is read in the same run too, and its alerts go out even when the
//! event list can't be read. Those three sources are read at once, and the tournament pages side by side
//! ([`PAGES_AT_ONCE`]), each then recorded in the site's order.
//!
//! A check that fails on the database (an `Err`) or on a bug (a panic) still ends its run as failed, after
//! sending the alerts whose changes it had already stored, and then fails as it did.

mod gathered;
mod pages;
mod sources;

use crate::bug::{Bug, caught, traced};
use crate::outlet::{AlertOutlet, TimedSource};
use crate::problem::Problem;
use crate::source_update::SourceRefresh;
use bounty_board_alerts::{Alert, AlertText, Notifications};
use bounty_board_core::clock::{Clock, local_date};
use bounty_board_core::dates::parse_date_range;
use bounty_board_core::events::{EventPage, Regional, tournament_type};
use bounty_board_core::failures::{Source, SourceError, failure_text_in};
use bounty_board_core::store::{RunOutcome, Runs, StoreError, UnitOfWork, UnitOfWorkFactory};
use bounty_board_events::{EventSource, Events, Prizes};
use bounty_board_i18n::Translator;
use bounty_board_settings::SettingsRepository;
use gathered::Gathered;
use sources::{PagesRead, Problems};
use std::collections::BTreeMap;
use std::error::Error;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::Arc;

const TARGET: &str = "bounty_board::check_site";

/// Official-site pages read at once: the site's CDN serves this many side by side without refusing any.
pub const PAGES_AT_ONCE: usize = 6;

/// How a check went.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CheckReport {
    pub outcome: RunOutcome,
    pub first_run: bool,
    /// Why the event list couldn't be read, when the check failed for it: `outcome.error` in words for the run log,
    /// kept here for the header to word when it shows it.
    pub check_problem: Option<Problem>,
    /// What went wrong reading the store events in this check (none when nothing); also part of `outcome.error`
    /// when the check was ok, but kept apart so the header can show each source's problem on its own.
    pub stores_problem: Option<Problem>,
    /// The same for the product list.
    pub products_problem: Option<Problem>,
}

/// Port: one check, as the scheduler runs it. An `Err` is the database failing; a panic is a bug. Either way the
/// run is ended as failed first.
pub trait SiteCheck: Send + Sync {
    fn run(&self) -> Result<CheckReport, StoreError>;
}

/// What a check is built from.
pub struct SiteCheckParts {
    pub source: Arc<dyn EventSource>,
    pub stores: Arc<dyn SourceRefresh>,
    pub products: Arc<dyn SourceRefresh>,
    pub outlet: Arc<dyn AlertOutlet>,
    pub timed: Arc<dyn TimedSource>,
    pub settings: Arc<dyn SettingsRepository>,
    pub clock: Arc<dyn Clock>,
}

/// A unit of work with everything a check writes.
pub trait CheckWork: Runs + Events + Prizes + Notifications {}

impl<W: Runs + Events + Prizes + Notifications> CheckWork for W {}

/// Checks the official site, the store events and the product list.
pub struct CheckSite<F> {
    uow: F,
    parts: SiteCheckParts,
    translator: &'static Translator,
}

impl<F> CheckSite<F>
where
    F: UnitOfWorkFactory,
    F::Work: CheckWork,
{
    pub fn new(uow: F, parts: SiteCheckParts) -> Self {
        Self {
            uow,
            parts,
            translator: bounty_board_i18n::shared(),
        }
    }

    /// The same check, writing in `translator`'s language.
    pub fn with_translator(self, translator: &'static Translator) -> Self {
        Self { translator, ..self }
    }

    fn text(&self) -> AlertText<'static> {
        AlertText::new(self.translator)
    }

    /// One check.
    pub fn check(&self) -> Result<CheckReport, StoreError> {
        tracing::info!(target: TARGET, "site check started");
        let run = traced("starting the run", self.start_run())?;
        let mut gathered = Gathered::default();
        match catch_unwind(AssertUnwindSafe(|| self.checked(run, &mut gathered))) {
            Ok(Ok(report)) => Ok(report),
            Ok(Err(error)) => {
                tracing::error!(target: TARGET, "site check crashed: {error}");
                self.abort(run, &mut gathered, &error);
                Err(error)
            }
            Err(panic) => {
                let bug = Bug::from_panic(panic.as_ref());
                tracing::error!(target: TARGET, "site check crashed: {bug}");
                self.abort(run, &mut gathered, &bug);
                resume_unwind(panic)
            }
        }
    }

    fn start_run(&self) -> Result<Run, StoreError> {
        let mut work = self.uow.begin()?;
        let id = work.runs().start(self.parts.clock.now())?;
        let first_run = work.events().is_empty()?;
        work.commit()?;
        Ok(Run { id, first_run })
    }

    /// After a crash: sends the alerts already stored but not yet sent (a retry won't find them again, the
    /// changes being stored), and ends the run as failed so the scheduler backs off. Both are logged if they fail.
    fn abort(&self, run: Run, gathered: &mut Gathered, error: &(dyn Error + 'static)) {
        let unsent = gathered.unsent(run);
        if !unsent.is_empty() {
            match caught(|| self.send(gathered, unsent)) {
                Ok(Ok(())) => {}
                Ok(Err(failed)) => tracing::error!(
                    target: TARGET,
                    "could not send the alerts found before the check crashed: {failed}"
                ),
                Err(bug) => tracing::error!(
                    target: TARGET,
                    "could not send the alerts found before the check crashed: {bug}"
                ),
            }
        }
        let problem = failure_text_in(self.translator, error, Source::OfficialSite);
        let outcome = failed(problem, gathered.store_events);
        let ended = caught(|| self.finish(run, outcome, Ended::default()));
        let why = match ended {
            Ok(Ok(_)) => return,
            Ok(Err(failed)) => failed.to_string(),
            Err(bug) => bug.0,
        };
        tracing::error!(target: TARGET, "could not end site check run {}: {why}", run.id);
    }

    /// Dispatches alerts, noting that it began: a crash during it must not send them a second time.
    fn send(&self, gathered: &mut Gathered, batch: Vec<Alert>) -> Result<(), StoreError> {
        gathered.sent = true;
        self.parts.outlet.dispatch(batch)
    }

    /// Whether the site warning is news: not when the previous run failed with the very same problem (it was
    /// sent then), so a layout that stays broken warns once and not at every retry.
    fn layout_warning_due(&self, problem: &str) -> Result<bool, StoreError> {
        let last = self.uow.begin()?.runs().last()?;
        let outcome = last.and_then(|run| run.outcome);
        Ok(outcome.is_none_or(|outcome| outcome.ok || outcome.error != problem))
    }

    fn checked(&self, run: Run, gathered: &mut Gathered) -> Result<CheckReport, StoreError> {
        let read = self.read_sources();
        gathered.store_events = read.stores.found;
        gathered.early = [read.stores.alerts, read.products.alerts].concat();
        let problems = Problems {
            stores: read.stores.problem,
            products: read.products.problem,
        };
        let pages = match read.pages {
            PagesRead::Read(pages) => pages,
            PagesRead::Failed(failure) => {
                let failed_alerts = self.site_failed(gathered, &failure);
                let problem = traced("sending the other sources' alerts", failed_alerts)?;
                let outcome = failed(problem.worded(), gathered.store_events);
                return self.finish(run, outcome, problems.ended(Some(problem)));
            }
        };
        self.update(&pages, run, gathered)?;
        let mut listed = std::mem::take(&mut gathered.problems);
        listed.extend(problems.both());
        let sent = self.send_found(run, &pages, gathered);
        let sent = traced("sending what the check found", sent)?;
        let outcome = RunOutcome {
            ok: true,
            pages_found: count(pages.len()),
            regionals_found: gathered.regional_count,
            alerts: count(sent),
            error: listed.join("\n"),
            store_events_found: gathered.store_events,
        };
        traced(
            "ending the run",
            self.finish(run, outcome, problems.ended(None)),
        )
    }

    /// Sends what the check found (on the first run: the summary in place of the tournaments' alerts); how many
    /// alerts that was.
    fn send_found(
        &self,
        run: Run,
        pages: &[EventPage],
        gathered: &mut Gathered,
    ) -> Result<usize, StoreError> {
        if run.first_run {
            let batch = [gathered.early.clone(), gathered.warnings.clone()].concat();
            let sent = 1 + batch.len();
            self.send(gathered, batch)?;
            self.first_run_summary(pages)?;
            return Ok(sent);
        }
        let due = self.parts.timed.due()?;
        let found = &mut gathered.found;
        found.extend(gathered.warnings.iter().cloned());
        found.extend(gathered.early.iter().cloned());
        found.extend(due);
        let batch = found.clone();
        let sent = batch.len();
        self.send(gathered, batch)?;
        Ok(sent)
    }

    /// The event list couldn't be read: the other sources' alerts still go out; the run's problem.
    fn site_failed(
        &self,
        gathered: &mut Gathered,
        failure: &sources::SiteFailure,
    ) -> Result<Problem, StoreError> {
        let early = gathered.early.clone();
        let problem = match failure {
            sources::SiteFailure::Source(error @ SourceError::Layout(_)) => {
                tracing::error!(target: TARGET, "site check failed: {error}");
                let problem = self.site_problem(error.clone());
                let words = problem.worded();
                if self.layout_warning_due(&words)? {
                    let warning = self.text().site_warning(&words);
                    self.send(gathered, [vec![warning], early].concat())?;
                } else {
                    tracing::info!(target: TARGET, "site layout warning already sent for this outage; not repeated");
                    self.send(gathered, early)?;
                }
                problem
            }
            sources::SiteFailure::Source(error) => {
                tracing::warn!(target: TARGET, "site check failed: {error}");
                self.send(gathered, early)?;
                self.site_problem(error.clone())
            }
            sources::SiteFailure::Bug(bug) => {
                tracing::error!(target: TARGET, "site check failed: {bug}");
                self.send(gathered, early)?;
                self.site_problem(bug.clone())
            }
        };
        Ok(problem)
    }

    fn failure(&self, error: &(dyn Error + 'static)) -> String {
        failure_text_in(self.translator, error, Source::OfficialSite)
    }

    /// A failure of the official site, in this check's language.
    fn site_problem(&self, error: impl Error + Send + Sync + 'static) -> Problem {
        Problem::new(error, Source::OfficialSite).in_words_of(self.translator)
    }

    fn first_run_summary(&self, pages: &[EventPage]) -> Result<(), StoreError> {
        let settings = self.parts.settings.current();
        let today = local_date(self.parts.clock.now());
        let tracked = self.uow.begin()?.events().regionals()?;
        let titles: BTreeMap<&str, &str> = pages
            .iter()
            .map(|p| (p.url.as_str(), p.title.as_str()))
            .collect();
        let mut upcoming: Vec<(jiff::civil::Date, Regional, String)> = Vec::new();
        for one in tracked {
            let span = parse_date_range(&one.regional.date_text);
            let title = titles.get(one.regional.page_url.as_str()).copied();
            let kind = tournament_type(title.unwrap_or_default());
            let followed = settings.alerts_for(&one.regional.region, kind);
            if let Some(span) = span.filter(|span| followed && span.end >= today) {
                upcoming.push((span.start, one.regional, kind.to_owned()));
            }
        }
        upcoming.sort_by_key(|entry| entry.0);
        let upcoming: Vec<(Regional, String)> =
            upcoming.into_iter().map(|(_, r, kind)| (r, kind)).collect();
        self.parts.outlet.record(&self.parts.timed.due()?)?;
        let summary = self.text().summary(pages, &upcoming);
        self.parts.outlet.dispatch(vec![summary])
    }

    fn finish(
        &self,
        run: Run,
        outcome: RunOutcome,
        problems: Ended,
    ) -> Result<CheckReport, StoreError> {
        let mut work = self.uow.begin()?;
        work.runs()
            .finish(run.id, &outcome, self.parts.clock.now())?;
        work.commit()?;
        tracing::info!(
            target: TARGET,
            "site check finished ok={} pages={} regionals={} store_events={} alerts={}",
            if outcome.ok { "True" } else { "False" },
            outcome.pages_found,
            outcome.regionals_found,
            outcome.store_events_found,
            outcome.alerts
        );
        Ok(CheckReport {
            outcome,
            first_run: run.first_run,
            check_problem: problems.check,
            stores_problem: problems.sources.stores,
            products_problem: problems.sources.products,
        })
    }
}

/// The problems a check ended with.
#[derive(Default)]
struct Ended {
    check: Option<Problem>,
    sources: Problems,
}

impl Problems {
    fn ended(self, check: Option<Problem>) -> Ended {
        Ended {
            check,
            sources: self,
        }
    }
}

impl<F> SiteCheck for CheckSite<F>
where
    F: UnitOfWorkFactory,
    F::Work: CheckWork,
{
    fn run(&self) -> Result<CheckReport, StoreError> {
        self.check()
    }
}

/// The run a check is recording.
#[derive(Debug, Clone, Copy)]
struct Run {
    id: i64,
    first_run: bool,
}

fn failed(error: String, store_events: i64) -> RunOutcome {
    RunOutcome {
        ok: false,
        error,
        store_events_found: store_events,
        ..RunOutcome::default()
    }
}

/// A length as the run log counts it.
fn count(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}
