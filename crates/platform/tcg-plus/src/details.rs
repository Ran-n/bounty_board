/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:06.222920
+ Revised: 	2026/12/20 01:12:03.361014
*/

//! [`StoreEventDetailSource`] for Bandai TCG+: the event page its own app and site show, read without an account.
//!
//! The formats' names come from the master data, read the first time a format is unknown and kept. One master
//! data read runs at a time, outside the lock (it is retried and can take a while): callers that need it wait for
//! that read's end, and the others go on. A format the master data has no name for is left out without reading
//! it again until a new format turns up; after a failed read, none is tried for [`MASTER_RETRY`].

use crate::TARGET;
use crate::api::API_BASE_URL;
use crate::page::{parse_event_details, parse_format_names};
use crate::reader::PageReader;
use bounty_board_core::failures::SourceError;
use bounty_board_core::python::json::read_json;
use bounty_board_core::python::values::{Unreadable, by_text_key};
use bounty_board_stores::{StoreEventDetailSource, StoreEventDetails};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// After the master data could not be read, how long before the next detail page tries it again.
pub const MASTER_RETRY: Duration = Duration::from_secs(300);

/// A monotonic clock (tests move it by hand).
pub type Monotonic = Arc<dyn Fn() -> Instant + Send + Sync>;

#[derive(Default)]
struct Formats {
    names: HashMap<i64, String>,
    /// Format IDs the last master data read had no name for, so they don't read it again.
    unnamed: HashSet<i64>,
    /// When the last master data read failed; no new read is tried for [`MASTER_RETRY`].
    failed_at: Option<Instant>,
    /// Whether a master data read is in flight: no two reads at once.
    reading: bool,
}

/// The TCG+ event pages.
pub struct TcgPlusEventDetails {
    reader: Arc<dyn PageReader>,
    base: String,
    now: Monotonic,
    formats: Mutex<Formats>,
    /// Told when a master data read ends.
    read_ended: Condvar,
}

impl TcgPlusEventDetails {
    pub fn new(reader: Arc<dyn PageReader>) -> Self {
        Self::at(reader, API_BASE_URL, Arc::new(Instant::now))
    }

    /// The pages under another API address, on another clock (tests).
    pub fn at(reader: Arc<dyn PageReader>, base: &str, now: Monotonic) -> Self {
        Self {
            reader,
            base: base.to_owned(),
            now,
            formats: Mutex::default(),
            read_ended: Condvar::new(),
        }
    }

    /// Names of the formats with these IDs, reading the master data the first time one is unknown (once per ID:
    /// one it had no name for stays left out until a new format turns up).
    pub(crate) fn format_names(&self, ids: &[i64]) -> Vec<String> {
        self.ensure_formats(ids);
        let formats = self.lock();
        let missing: Vec<i64> = ids
            .iter()
            .copied()
            .filter(|id| !formats.names.contains_key(id))
            .collect();
        if !missing.is_empty() {
            tracing::warn!(target: TARGET, "TCG+ formats {missing:?} have no name in the master data; left out");
        }
        ids.iter()
            .filter_map(|id| formats.names.get(id).cloned())
            .collect()
    }

    /// Reads the master data when one of `ids` is unknown: one read at a time, the others needing it wait for that
    /// one's end (its answer, or its failure's back-off, decides whether there is more to read).
    fn ensure_formats(&self, ids: &[i64]) {
        let mut formats = self.lock();
        loop {
            let unknown = ids
                .iter()
                .any(|id| !formats.names.contains_key(id) && !formats.unnamed.contains(id));
            let backing_off = formats
                .failed_at
                .is_some_and(|at| (self.now)().duration_since(at) < MASTER_RETRY);
            if !unknown || backing_off {
                return;
            }
            if !formats.reading {
                break;
            }
            formats = self
                .read_ended
                .wait_while(formats, |f| f.reading)
                .unwrap_or_else(PoisonError::into_inner);
        }
        formats.reading = true;
        drop(formats);
        let _ending = ReadEnds(self); // also on a bug: the waiting ones must not wait for ever
        self.read_formats(ids);
    }

    /// Reads the master data (no lock held) and publishes what it says, or the failure's back-off.
    fn read_formats(&self, wanted: &[i64]) {
        let read = self.json(&format!("{}/masterdata", self.base), "master data");
        match read.and_then(|master| parse_format_names(&master)) {
            Ok(names) => {
                let mut formats = self.lock();
                formats.unnamed.extend(wanted);
                formats.unnamed.retain(|id| !names.contains_key(id));
                formats.names = names;
                formats.failed_at = None;
            }
            Err(error) => {
                self.lock().failed_at = Some((self.now)());
                tracing::warn!(
                    target: TARGET,
                    "TCG+ format names unreadable, formats left out for {} s: {error}",
                    MASTER_RETRY.as_secs()
                );
            }
        }
    }

    /// The `success` object of a TCG+ answer; `Err` when there is none.
    pub(crate) fn json(&self, url: &str, what: &str) -> Result<Map<String, Value>, SourceError> {
        let text = self.reader.fetch(url)?;
        let unexpected =
            |why: String| SourceError::Layout(format!("TCG+ {what}: unexpected answer{why}"));
        let answer =
            read_json(&text).map_err(|error| unexpected(format!(" ({})", error.repr())))?;
        let body = match &answer {
            Value::Object(map) => map
                .get("success")
                .ok_or_else(|| unexpected(format!(" ({})", Unreadable::key("success"))))?,
            other => return Err(unexpected(format!(" ({})", by_text_key(other)))),
        };
        match body {
            Value::Object(body) => Ok(body.clone()),
            _ => Err(unexpected(String::new())),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Formats> {
        self.formats.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(test)]
    pub(crate) fn know_formats(&self, names: HashMap<i64, String>) {
        self.lock().names = names;
    }

    #[cfg(test)]
    pub(crate) fn reading_master(&self) -> bool {
        self.lock().reading
    }
}

/// Ends the master data read in flight when dropped, and wakes those waiting for it.
struct ReadEnds<'a>(&'a TcgPlusEventDetails);

impl Drop for ReadEnds<'_> {
    fn drop(&mut self) {
        self.0.lock().reading = false;
        self.0.read_ended.notify_all();
    }
}

impl StoreEventDetailSource for TcgPlusEventDetails {
    fn details(&self, event_id: i64) -> Result<StoreEventDetails, SourceError> {
        let body = self.json(
            &format!("{}/user/event/{event_id}", self.base),
            &format!("event {event_id}"),
        )?;
        parse_event_details(&body, &mut |ids| self.format_names(ids))
    }
}
