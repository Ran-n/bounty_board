/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:01.519049
+ Revised: 	2026/12/15 12:57:01.519049
*/

//! In-memory fakes of this crate's ports and the shared test values (`tests/fakes.py`'s part for the base), for
//! the tests of this crate and the crates above it (feature `test-support`).

use crate::clock::Clock;
use crate::events::{EventPage, Regional};
use crate::pictures::{PictureError, PictureFiles};
use crate::store::{DataCounts, RunLog, RunOutcome, RunRecord, StatsStore, StoreError};
use jiff::{Span, Timestamp};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

/// The moment every fake world starts at: 2026-10-04 10:00 UTC.
pub fn start() -> Timestamp {
    Timestamp::from_second(1_791_108_000)
        .unwrap_or_else(|error| panic!("the start moment: {error}"))
}

/// The tournament page the fake tournaments are listed on.
pub const REG_URL: &str = "https://example.test/events/regional-a.html";
/// The site's events list.
pub const EVENTS_URL: &str = "https://example.test/events/";

/// An event page as the fakes build it (`page()` in Python): change fields with struct update syntax.
pub fn page(url: &str) -> EventPage {
    EventPage {
        url: url.to_owned(),
        title: "Regionals A".to_owned(),
        kind: "Tournament".to_owned(),
        period: "2026".to_owned(),
    }
}

/// A tournament as the fakes build it (`regional()` in Python): change fields with struct update syntax.
pub fn regional() -> Regional {
    Regional {
        page_url: REG_URL.to_owned(),
        region: "Europe".to_owned(),
        organizer: "Victory Road".to_owned(),
        date_text: "November 28-29, 2026".to_owned(),
        venue: "IFA, Elx, Spain".to_owned(),
        link: "https://reg.test/1".to_owned(),
        registration_note: String::new(),
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A clock that only moves when told; clones share the time.
#[derive(Debug, Clone)]
pub struct FakeClock(Arc<Mutex<Timestamp>>);

impl FakeClock {
    pub fn new(now: Timestamp) -> Self {
        Self(Arc::new(Mutex::new(now)))
    }

    pub fn set(&self, now: Timestamp) {
        *locked(&self.0) = now;
    }

    /// Moves the time on by `span` (hours at most: a timestamp has no calendar).
    pub fn advance(&self, span: Span) {
        let mut now = locked(&self.0);
        *now = now
            .checked_add(span)
            .unwrap_or_else(|error| panic!("advance the fake clock: {error}"));
    }
}

impl Default for FakeClock {
    fn default() -> Self {
        Self::new(start())
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Timestamp {
        *locked(&self.0)
    }
}

/// Saved pictures kept as a set of URLs; downloads are recorded, and those in `failing` fail.
#[derive(Debug, Default)]
pub struct FakePictureFiles {
    pub saved: Mutex<BTreeSet<String>>,
    pub failing: Mutex<BTreeSet<String>>,
    pub downloads: Mutex<Vec<String>>,
}

impl FakePictureFiles {
    pub fn with_saved(urls: &[&str]) -> Self {
        let fake = Self::default();
        locked(&fake.saved).extend(urls.iter().map(|url| (*url).to_owned()));
        fake
    }

    pub fn fail(&self, url: &str) {
        locked(&self.failing).insert(url.to_owned());
    }

    pub fn downloaded(&self) -> Vec<String> {
        locked(&self.downloads).clone()
    }
}

impl PictureFiles for FakePictureFiles {
    fn has(&self, url: &str) -> bool {
        locked(&self.saved).contains(url)
    }

    fn download(&self, url: &str) -> Result<(), PictureError> {
        locked(&self.downloads).push(url.to_owned());
        if locked(&self.failing).contains(url) {
            return Err(PictureError(format!("{url}: HTTP 404")));
        }
        locked(&self.saved).insert(url.to_owned());
        Ok(())
    }

    fn local_path(&self, url: &str) -> Option<PathBuf> {
        let name = url.rsplit('/').next().unwrap_or(url);
        self.has(url)
            .then(|| PathBuf::from("C:/pictures").join(name))
    }
}

/// The run log in memory.
#[derive(Debug, Default)]
pub struct MemoryRunLog {
    pub runs: BTreeMap<i64, RunRecord>,
}

impl RunLog for MemoryRunLog {
    fn start(&mut self, now: Timestamp) -> Result<i64, StoreError> {
        let id = self.runs.keys().next_back().map_or(1, |last| last + 1);
        let record = RunRecord {
            id,
            started_at: now,
            finished_at: None,
            outcome: None,
        };
        self.runs.insert(id, record);
        Ok(id)
    }

    fn finish(
        &mut self,
        run_id: i64,
        outcome: &RunOutcome,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let run = self
            .runs
            .get_mut(&run_id)
            .ok_or_else(|| StoreError::Missing(format!("run {run_id}")))?;
        run.finished_at = Some(now);
        run.outcome = Some(outcome.clone());
        Ok(())
    }

    fn last(&mut self) -> Result<Option<RunRecord>, StoreError> {
        Ok(self.runs.values().next_back().cloned())
    }

    fn last_successful(&mut self) -> Result<Option<RunRecord>, StoreError> {
        let ok = |run: &&RunRecord| run.outcome.as_ref().is_some_and(|o| o.ok);
        Ok(self.runs.values().rev().find(ok).cloned())
    }
}

/// Counts given up front.
#[derive(Debug, Default)]
pub struct FixedStats(pub DataCounts);

impl StatsStore for FixedStats {
    fn counts(&mut self) -> Result<DataCounts, StoreError> {
        Ok(self.0)
    }
}
