/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:08.011747
+ Revised: 	2026/12/23 15:00:14.278185
*/

//! Which store events are worth an alert: after a search (new, changed, cancelled, gone), and when the clock makes
//! a reminder or a registration opening due.

use super::{EntryBook, LISTED_SLACK};
use bounty_board_alerts::{Alert, AlertKind, AlertText, ChangeLog, Notifications, Restored};
use bounty_board_alerts::{opening_pending, sent_since_change};
use bounty_board_core::diff::Diff;
use bounty_board_core::geo::Coordinates;
use bounty_board_core::store::StoreError;
use bounty_board_i18n::Translator;
use bounty_board_settings::Settings;
use bounty_board_stores::{StoreEvent, StoreEvents, StoredStoreEvent, distance_from};
use jiff::{SignedDuration, Timestamp};
use std::collections::BTreeMap;

/// One search as stored: what it changed and what was stored before it.
pub(crate) struct SearchRead<'a> {
    pub settings: &'a Settings,
    pub origin: Coordinates,
    /// When the search before this one was stored (`None`: this is the first).
    pub previous_sync: Option<Timestamp>,
    pub stored: &'a BTreeMap<i64, StoredStoreEvent>,
    pub diff: &'a Diff<i64, StoreEvent>,
}

impl SearchRead<'_> {
    fn wanted(&self, event: &StoreEvent) -> bool {
        let km = distance_from(Some(self.origin), event);
        self.settings
            .stores
            .alerts_for(event.store_id, km, &event.kind())
    }

    /// Listed after the previous search (or with no listing time): news, not an event that came into range.
    fn newly_listed(&self, event: &StoreEvent) -> bool {
        let Some(previous) = self.previous_sync else {
            return false;
        };
        event
            .listed_at
            .is_none_or(|listed| listed >= previous - LISTED_SLACK)
    }

    /// The stored event `id`. A removed event that isn't stored is a bug (the diff was made from the stored ones).
    fn stored_event(&self, id: i64) -> &StoreEvent {
        let stored = self.stored.get(&id);
        &stored
            .unwrap_or_else(|| panic!("the removed store event {id} isn't among the stored ones"))
            .event
    }

    pub fn alerts(&self, translator: &Translator) -> Vec<Alert> {
        let text = AlertText::new(translator);
        let switches = &self.settings.alerts;
        let mut found = Vec::new();
        if switches.new_store_events {
            let added = self.diff.added.iter();
            let news = added.filter(|e| self.newly_listed(e) && self.wanted(e));
            found.extend(news.map(|e| text.new_store_event(e)));
        }
        for m in &self.diff.matched {
            if (m.changes.is_empty() && !m.restored) || !self.wanted(&m.value) {
                continue;
            }
            let cancelled = m.value.cancelled && m.changes.iter().any(|c| c.field == "cancelled");
            if if cancelled {
                switches.removals
            } else {
                switches.changes
            } {
                let restored = Restored::from(m.restored);
                found.push(text.store_event_changed(&m.value, &m.changes, restored));
            }
        }
        if switches.removals {
            let gone = self.diff.removed.iter().map(|id| self.stored_event(*id));
            let wanted = gone.filter(|e| self.wanted(e));
            found.extend(wanted.map(|e| text.store_event_removed(e)));
        }
        found
    }
}

/// The store events' log lookups: their last changes and the notification log.
struct StoreLog<'w, W>(&'w mut W);

impl<W: StoreEvents + Notifications> ChangeLog for StoreLog<'_, W> {
    fn last_change(&mut self, owner_id: i64, field: &str) -> Result<Option<Timestamp>, StoreError> {
        self.0.store_events().last_change(owner_id, field)
    }

    fn was_sent(
        &mut self,
        kind: &str,
        owner_id: i64,
        since: Option<Timestamp>,
    ) -> Result<bool, StoreError> {
        self.0
            .notifications()
            .sent_for_store_event(kind, owner_id, since)
    }
}

fn sent<W: StoreEvents + Notifications>(
    work: &mut W,
    kind: AlertKind,
    about: (i64, &str),
    now: Timestamp,
) -> Result<bool, StoreError> {
    sent_since_change(&mut StoreLog(work), kind, about, now)
}

/// What one look for due store event alerts goes by.
pub(super) struct DueLook<'a> {
    pub settings: &'a Settings,
    pub origin: Option<Coordinates>,
    pub now: Timestamp,
    pub entries: &'a dyn EntryBook,
    pub translator: &'a Translator,
}

impl DueLook<'_> {
    pub fn due<W: StoreEvents + Notifications>(
        &self,
        work: &mut W,
    ) -> Result<Vec<Alert>, StoreError> {
        let text = AlertText::new(self.translator);
        let mut due = Vec::new();
        for tracked in work.store_events().tracked()? {
            let e = &tracked.event;
            let gone = tracked.removed_at.is_some() || e.cancelled;
            if gone || e.starts_at.timestamp() <= self.now || !self.wanted(e) {
                continue;
            }
            if let Some(days_left) = self.reminder_due(work, e)? {
                due.push(text.store_reminder(e, days_left));
            }
            if self.opening_due(work, e)? {
                due.push(text.store_registration_opening(e));
            }
        }
        Ok(due)
    }

    fn wanted(&self, event: &StoreEvent) -> bool {
        let km = distance_from(self.origin, event);
        self.settings
            .stores
            .alerts_for(event.store_id, km, &event.kind())
    }

    /// The days left when the event's reminder is due and not sent for its start time yet.
    fn reminder_due<W: StoreEvents + Notifications>(
        &self,
        work: &mut W,
        event: &StoreEvent,
    ) -> Result<Option<i64>, StoreError> {
        let alerts = &self.settings.alerts;
        let today = bounty_board_core::clock::local_date(self.now);
        let days_left = i64::from((event.starts_at.date() - today).get_days());
        let reminds = alerts.reminders
            && (!alerts.reminders_entered_only || self.entries.entered_by_anyone(event.id))
            && days_left <= self.settings.stores.remind_days_before;
        if !reminds
            || sent(
                work,
                AlertKind::StoreReminder,
                (event.id, "starts_at"),
                self.now,
            )?
        {
            return Ok(None);
        }
        Ok(Some(days_left))
    }

    fn opening_due<W: StoreEvents + Notifications>(
        &self,
        work: &mut W,
        event: &StoreEvent,
    ) -> Result<bool, StoreError> {
        if !self.settings.alerts.registration_opening {
            return Ok(false);
        }
        let lead = SignedDuration::from_mins(self.settings.registration_lead_minutes);
        let kind = AlertKind::StoreRegistrationOpening;
        opening_pending(event.registration_opens_at, lead, self.now, || {
            sent(work, kind, (event.id, "registration_opens_at"), self.now)
        })
    }
}
