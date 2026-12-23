/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:06.730270
+ Revised: 	2026/12/23 15:00:13.535299
*/

//! Recording what the event list and the tournament pages say: the pages' and tournaments' changes, prizes, the
//! venues the parser missed, and the alerts each stored change raises.

use super::gathered::Gathered;
use super::{CheckSite, CheckWork, PAGES_AT_ONCE, TARGET};
use crate::bug::{Bug, traced};
use bounty_board_alerts::{AlertKind, AlertPolicy, Notifications, TournamentRead, page_wanted};
use bounty_board_core::clock::local_date;
use bounty_board_core::diff::{Diff, StoredPage, StoredRegional, diff_pages, diff_regionals};
use bounty_board_core::events::{EventPage, Regional, tournament_type};
use bounty_board_core::failures::SourceError;
use bounty_board_core::fan_out::{Failure, Outcome, Plan, fan_out, fan_out_all};
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use bounty_board_events::prizes::prize_change;
use bounty_board_events::{Events, Prizes, RegionalsPage};
use jiff::Timestamp;
use std::collections::BTreeMap;
use std::error::Error;

/// One tournament page's read, as the fan-out gives it.
type PageOutcome = Outcome<String, RegionalsPage, SourceError>;
/// The event pages stored before a check, by address.
type StoredPages = BTreeMap<String, StoredPage>;
/// What changed in the event list.
type PageDiff = Diff<String, EventPage>;

/// What one recording goes by.
struct Recording<'a> {
    now: Timestamp,
    titles: &'a BTreeMap<String, String>,
    policy: AlertPolicy<'a>,
}

impl Recording<'_> {
    /// The title of the page at `url`. A page that isn't in the event list is a bug (the addresses come from it).
    fn title(&self, url: &str) -> &str {
        let title = self.titles.get(url);
        title.unwrap_or_else(|| panic!("tournament page {url} isn't in the event list"))
    }
}

/// A tournament page by its title and address.
#[derive(Clone, Copy)]
struct Named<'a> {
    title: &'a str,
    url: &'a str,
}

/// A tournament page's read, to store.
#[derive(Clone, Copy)]
struct Listed<'a> {
    url: &'a str,
    listing: &'a RegionalsPage,
    diff: &'a Diff<i64, Regional>,
}

/// What changed on a tournament page; nothing counts as removed while some of its venues couldn't be read, since one of
/// them may be the one that seems gone.
fn listed_diff(
    stored: &[StoredRegional],
    listing: &RegionalsPage,
    url: &str,
) -> Diff<i64, Regional> {
    let mut diff = diff_regionals(stored, &listing.regionals);
    if listing.missed > 0 && !diff.removed.is_empty() {
        tracing::warn!(target: TARGET, "{} tournament(s) not found on {url}, whose venues weren't all read: kept", diff.removed.len());
        diff.removed.clear();
    }
    diff
}

impl<F> CheckSite<F>
where
    F: UnitOfWorkFactory,
    F::Work: CheckWork,
{
    /// Records what changed into `gathered`: its alerts, warnings about pages the parser couldn't fully read, the
    /// number of tournaments found and the problems met. Alerts are added as soon as their changes are stored.
    pub(super) fn update(
        &self,
        pages: &[EventPage],
        run: super::Run,
        gathered: &mut Gathered,
    ) -> Result<(), StoreError> {
        let (now, settings) = (self.parts.clock.now(), self.parts.settings.current());
        let (stored, page_diff) = traced("storing the event list", self.store_pages(pages, now))?;
        // The first run sends a summary instead of per-page alerts, so it needs no locations; the venues are only
        // for the alerts the keywords let through.
        let locations = if run.first_run || !settings.alerts.new_events {
            BTreeMap::new()
        } else {
            let wanted: Vec<&EventPage> = page_diff
                .added
                .iter()
                .filter(|p| page_wanted(&settings, p))
                .collect();
            self.locations(&wanted)
        };
        let policy = AlertPolicy {
            settings: &settings,
            today: local_date(now),
            text: self.text(),
        };
        let previous: BTreeMap<String, EventPage> =
            stored.into_iter().map(|(url, s)| (url, s.page)).collect();
        gathered
            .found
            .extend(policy.page_alerts(&page_diff, &previous, &locations));
        let titles: BTreeMap<String, String> = pages
            .iter()
            .map(|p| (p.url.clone(), p.title.clone()))
            .collect();
        let recording = Recording {
            now,
            titles: &titles,
            policy,
        };
        let urls = self.parts.source.tournament_pages(pages);
        let read = |url: &String| self.parts.source.fetch_regionals(url);
        let plan = Plan::new(PAGES_AT_ONCE, "tournament-page");
        fan_out(urls, read, &plan, |outcomes| {
            outcomes.try_for_each(|outcome| {
                let doing = format!("recording tournament page {}", outcome.item);
                traced(&doing, self.record_page(&recording, outcome, gathered))
            })
        })
    }

    /// Stores the event list's changes; the pages stored before and what changed.
    fn store_pages(
        &self,
        pages: &[EventPage],
        now: Timestamp,
    ) -> Result<(StoredPages, PageDiff), StoreError> {
        let mut work = self.uow.begin()?;
        let stored = work.events().stored_pages()?;
        let stored_pages: Vec<_> = stored.values().cloned().collect();
        let page_diff = diff_pages(&stored_pages, pages);
        work.events().apply_page_diff(&page_diff, now)?;
        work.commit()?;
        Ok((stored, page_diff))
    }

    /// Records one tournament page's read. One page failing, even on a bug, must not drop the others': it is
    /// reported and the rest go on.
    fn record_page(
        &self,
        recording: &Recording<'_>,
        outcome: PageOutcome,
        gathered: &mut Gathered,
    ) -> Result<(), StoreError> {
        let url = outcome.item;
        let title = recording.title(&url);
        let page = Named { title, url: &url };
        let listing = match outcome.result {
            Ok(listing) => listing,
            Err(failure) => {
                self.page_failed(&page, failure, gathered);
                return Ok(());
            }
        };
        self.missed_venues(&page, listing.missed, gathered)?;
        let stored = self.uow.begin()?.events().stored_regionals(&url)?;
        if listing.regionals.is_empty() {
            self.nothing_listed(&page, &stored, gathered);
            return Ok(());
        }
        let diff = listed_diff(&stored, &listing, &url);
        let listed = Listed {
            url: &url,
            listing: &listing,
            diff: &diff,
        };
        let new_ids = self.store_listing(&listed, recording.now)?;
        let previous: BTreeMap<i64, Regional> =
            stored.into_iter().map(|s| (s.id, s.regional)).collect();
        let read = TournamentRead {
            diff: &diff,
            new_ids: &new_ids,
            previous: &previous,
        };
        let alerts = recording
            .policy
            .regional_alerts(&read, tournament_type(title))
            .unwrap_or_else(|mismatch| panic!("tournament page {url}: {mismatch}"));
        gathered.found.extend(alerts);
        gathered.regional_count += super::count(listing.regionals.len());
        Ok(())
    }

    /// A page listing no tournament: diffing an empty list would mark every stored one removed. A page that never
    /// listed any (side-event pages) is fine; one that used to is a parsing problem.
    fn nothing_listed(&self, page: &Named<'_>, stored: &[StoredRegional], gathered: &mut Gathered) {
        let Named { title, url } = *page;
        if stored.iter().any(|s| !s.removed) {
            tracing::warn!(target: TARGET, "no regionals parsed on {url}, which listed some before; skipped");
            let problem = self
                .translator
                .t("failure.no_regionals", &[("page", &title)]);
            gathered.problems.push(problem);
        } else {
            tracing::debug!(target: TARGET, "no regionals listed on {url}");
        }
    }

    /// Notes a tournament page that couldn't be read, in the log and the run's problems.
    fn page_failed(
        &self,
        page: &Named<'_>,
        failure: Failure<SourceError>,
        gathered: &mut Gathered,
    ) {
        let Named { title, url } = *page;
        let failure: Box<dyn Error> = match failure {
            Failure::Error(error) => {
                tracing::warn!(target: TARGET, "tournament page {url} unreadable: {error}");
                Box::new(error)
            }
            Failure::Bug(bug) => {
                tracing::error!(target: TARGET, "tournament page {url} failed: {bug}");
                Box::new(Bug(bug))
            }
        };
        let error = self.failure(failure.as_ref());
        let values = [
            ("page", &title as &dyn std::fmt::Display),
            ("error", &error),
        ];
        gathered
            .problems
            .push(self.translator.t("failure.on_page", &values));
    }

    /// Stores the page's tournaments and prizes; the new tournaments' IDs.
    fn store_listing(&self, listed: &Listed<'_>, now: Timestamp) -> Result<Vec<i64>, StoreError> {
        let Listed { url, listing, diff } = *listed;
        let mut work = self.uow.begin()?;
        let new_ids = work.events().apply_regional_diff(diff, now)?;
        let stored_prizes = work.prizes().all()?.remove(url).unwrap_or_default();
        if !listing.prizes.is_empty() {
            let change = (!stored_prizes.is_empty())
                .then(|| prize_change(&stored_prizes, &listing.prizes))
                .flatten();
            if let Some(change) = change {
                work.events().add_page_changes(url, &[change], now)?;
                tracing::info!(target: TARGET, "prizes changed on {url}");
            }
            work.prizes().replace(url, &listing.prizes)?;
            work.prizes().replace_pictures(url, &listing.pictures)?;
        } else if !stored_prizes.is_empty() {
            tracing::warn!(target: TARGET, "no prize table parsed on {url}, which had one; keeping the stored one");
        } else {
            // festival and side-event pages never have one
            tracing::debug!(target: TARGET, "no prize table on {url}");
        }
        work.commit()?;
        Ok(new_ids)
    }

    /// Reports venues a page names but the parser couldn't read, if any: every run in the log and the run's
    /// problems, and once per page as a warning alert.
    fn missed_venues(
        &self,
        page: &Named<'_>,
        missed: usize,
        gathered: &mut Gathered,
    ) -> Result<(), StoreError> {
        let Named { title, url } = *page;
        if missed == 0 {
            return Ok(());
        }
        tracing::warn!(target: TARGET, "{missed} venue(s) on {url} could not be parsed; the page layout is new");
        let count = super::count(missed);
        let problem = self
            .translator
            .tn("failure.missed_venues", count, &[("page", &title)]);
        gathered.problems.push(problem);
        let kind = AlertKind::SiteWarning.value();
        if !self
            .uow
            .begin()?
            .notifications()
            .sent_for_page(kind, url, None)?
        {
            gathered
                .warnings
                .push(self.text().missed_venues(title, url, count));
        }
        Ok(())
    }

    /// The venues of each new page; a page that can't be read is left out, and its alert says so.
    fn locations(&self, pages: &[&EventPage]) -> BTreeMap<String, Vec<String>> {
        let urls: Vec<String> = pages.iter().map(|p| p.url.clone()).collect();
        let read = |url: &String| self.parts.source.fetch_locations(url);
        let plan = Plan::new(PAGES_AT_ONCE, "page-location");
        let mut found = BTreeMap::new();
        for outcome in fan_out_all(urls, read, &plan) {
            let url = outcome.item;
            match outcome.result {
                Ok(venues) => {
                    found.insert(url, venues);
                }
                Err(Failure::Error(error)) => {
                    tracing::warn!(target: TARGET, "could not read the location of {url}: {error}");
                }
                // a bug on one page: the pages are stored already, their alerts must go
                Err(Failure::Bug(bug)) => {
                    tracing::error!(target: TARGET, "reading the location of {url} failed: {bug}");
                }
            }
        }
        found
    }
}
