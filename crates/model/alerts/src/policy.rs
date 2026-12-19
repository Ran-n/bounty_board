/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:15.832521
+ Revised: 	2026/12/15 20:57:15.414734
*/

//! Which detected changes become alerts, given the user's preferences.

use crate::TARGET;
use crate::alert::{Alert, Restored, Tournament};
use crate::page_alerts::ended_on;
use crate::text::AlertText;
use bounty_board_core::diff::Diff;
use bounty_board_core::events::{EventPage, Regional};
use bounty_board_settings::Settings;
use jiff::civil::Date;
use std::collections::BTreeMap;

/// Whether the user's keywords let alerts about this page through.
pub fn page_wanted(settings: &Settings, page: &EventPage) -> bool {
    settings.matches_keywords(&format!("{} {}", page.title, page.kind))
}

/// One tournament page's read: what changed, the IDs the new tournaments were stored under (in the order of
/// `diff.added`), and the tournaments as they were before, by ID.
#[derive(Debug, Clone, Copy)]
pub struct TournamentRead<'a> {
    pub diff: &'a Diff<i64, Regional>,
    pub new_ids: &'a [i64],
    pub previous: &'a BTreeMap<i64, Regional>,
}

/// A tournament page's read whose stored IDs don't pair one to one with its new tournaments (Python's
/// `zip(strict=True)`): a bug in the check, so no alert is made from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{ids} tournament ID(s) were stored for {added} new tournament(s)")]
pub struct MismatchedIds {
    pub ids: usize,
    pub added: usize,
}

/// Turns what a check found into the alerts the settings let through.
#[derive(Clone, Copy)]
pub struct AlertPolicy<'a> {
    pub settings: &'a Settings,
    /// Tells an ended event from one taken down early.
    pub today: Date,
    pub text: AlertText<'a>,
}

impl AlertPolicy<'_> {
    /// Alerts for the event list's diff. `locations` maps new pages' URLs to their venues, for their alerts; a
    /// page missing from it couldn't be read.
    pub fn page_alerts(
        &self,
        diff: &Diff<String, EventPage>,
        previous: &BTreeMap<String, EventPage>,
        locations: &BTreeMap<String, Vec<String>>,
    ) -> Vec<Alert> {
        let alerts = &self.settings.alerts;
        let wanted = |page: &EventPage| page_wanted(self.settings, page);
        let mut found = Vec::new();
        if alerts.new_events {
            found.extend(diff.added.iter().filter(|p| wanted(p)).map(|p| {
                self.text
                    .new_event(p, locations.get(&p.url).map(Vec::as_slice))
            }));
        }
        if alerts.changes {
            found.extend(
                diff.changed()
                    .into_iter()
                    .filter(|m| wanted(&m.value))
                    .map(|m| self.text.event_changed(&m.value, &m.changes)),
            );
        }
        let gone = diff.removed.iter().filter_map(|url| known(previous, url));
        found.extend(
            gone.filter(|p| wanted(p) && self.gone_wanted(&p.period))
                .map(|p| self.text.event_removed(p, self.today)),
        );
        found
    }

    /// Alerts for one tournament page's diff; `tournament` is that page's type (Regional, Treasure Cup, ...).
    ///
    /// # Errors
    /// [`MismatchedIds`] when new-tournament alerts are on and `read.new_ids` and `read.diff.added` differ in
    /// length.
    pub fn regional_alerts(
        &self,
        read: &TournamentRead<'_>,
        tournament: &str,
    ) -> Result<Vec<Alert>, MismatchedIds> {
        let wanted = |r: &Regional| self.settings.alerts_for(&r.region, tournament);
        let typed = |id: i64, regional| Tournament {
            id,
            regional,
            kind: tournament,
        };
        let mut found = Vec::new();
        if self.settings.alerts.new_regionals {
            let added = paired(read)?;
            found.extend(
                added
                    .filter(|(_, r)| wanted(r))
                    .map(|(id, r)| self.text.new_regional(&typed(*id, r))),
            );
        }
        if self.settings.alerts.changes {
            let matched = read.diff.matched.iter();
            found.extend(
                matched
                    .filter(|m| (!m.changes.is_empty() || m.restored) && wanted(&m.value))
                    .map(|m| {
                        let restored = Restored::from(m.restored);
                        self.text
                            .regional_changed(&typed(m.key, &m.value), &m.changes, restored)
                    }),
            );
        }
        let gone = read
            .diff
            .removed
            .iter()
            .filter_map(|id| known(read.previous, id).map(|r| (*id, r)));
        found.extend(
            gone.filter(|(_, r)| wanted(r) && self.gone_wanted(&r.date_text))
                .map(|(id, r)| self.text.regional_removed(&typed(id, r), self.today)),
        );
        Ok(found)
    }

    /// Whether to alert about something that left the site: ended ones and removed ones have their own switch.
    fn gone_wanted(&self, dates: &str) -> bool {
        if ended_on(dates, self.today).is_some() {
            self.settings.alerts.ended
        } else {
            self.settings.alerts.removals
        }
    }
}

/// The new tournaments with the IDs they were stored under, which must be as many.
fn paired<'r>(
    read: &TournamentRead<'r>,
) -> Result<impl Iterator<Item = (&'r i64, &'r Regional)>, MismatchedIds> {
    let (ids, added) = (read.new_ids.len(), read.diff.added.len());
    if ids != added {
        let mismatch = MismatchedIds { ids, added };
        tracing::error!(target: TARGET, "new tournament alerts not made: {mismatch}");
        return Err(mismatch);
    }
    Ok(read.new_ids.iter().zip(&read.diff.added))
}

/// What was stored under `key` before the check; a key the diff names but the store didn't give is logged.
fn known<'a, K: Ord + std::fmt::Debug, V>(previous: &'a BTreeMap<K, V>, key: &K) -> Option<&'a V> {
    let found = previous.get(key);
    if found.is_none() {
        tracing::error!(target: TARGET, "{key:?} is gone but was not stored before the check");
    }
    found
}
