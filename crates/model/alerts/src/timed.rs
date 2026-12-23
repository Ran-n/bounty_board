/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:20.954053
+ Revised: 	2026/12/23 15:00:13.535645
*/

//! Use case: alerts that depend on the clock rather than on site changes.
//!
//! - Reminder N days before a followed Regional starts. Sent once per date: if the date changes afterwards, a new
//!   reminder is due for the new date. With "entered only" on, just for the tournaments a saved player is going
//!   to.
//! - Registration opening, a configurable lead time before the moment parsed from the page's note. Sent once per
//!   note; still sent up to `OPENING_GRACE` late when the PC was off at the time.
//!
//! Other clock-driven alerts (store events, product releases) plug in through [`TimedAlerts::also`].

use crate::alert::{Alert, AlertKind, Tournament};
use crate::log::Notifications;
use crate::text::AlertText;
use bounty_board_core::clock::{Clock, local_date};
use bounty_board_core::dates::{DateRange, parse_date_range};
use bounty_board_core::events::tournament_type;
use bounty_board_core::store::{StoreError, UnitOfWorkFactory};
use bounty_board_core::tracking::TrackedRegional;
use bounty_board_events::ports::Events;
use bounty_board_events::registration::{opening_due, parse_registration_opening};
use bounty_board_players::Attendance;
use bounty_board_settings::{Settings, SettingsRepository};
use jiff::{SignedDuration, Timestamp};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const TARGET: &str = "bounty_board::timed_alerts";

/// Clock-driven alerts of another kind (store events, product releases).
pub trait DueAlerts: Send + Sync {
    fn due(&self) -> Result<Vec<Alert>, StoreError>;
}

/// The notification log's and a tracked table's own lookups, so one rule serves Regionals, store events and
/// products alike.
pub trait ChangeLog {
    /// When `field` of `owner_id` last changed; `None` when it never did.
    fn last_change(&mut self, owner_id: i64, field: &str) -> Result<Option<Timestamp>, StoreError>;

    /// Whether an alert of `kind` about `owner_id` was logged at or after `since` (ever, when `None`).
    fn was_sent(
        &mut self,
        kind: &str,
        owner_id: i64,
        since: Option<Timestamp>,
    ) -> Result<bool, StoreError>;
}

/// Whether `kind` went out for `owner_id` since `field` last changed (ever, if it never has, or if it changed after
/// `now`: seen while the PC's clock was ahead, nothing sent since would count and the alert would go out at every look).
pub fn sent_since_change(
    log: &mut dyn ChangeLog,
    kind: AlertKind,
    (owner_id, field): (i64, &str),
    now: Timestamp,
) -> Result<bool, StoreError> {
    let since = log.last_change(owner_id, field)?.filter(|at| *at <= now);
    log.was_sent(kind.value(), owner_id, since)
}

/// Whether a registration opening is to be announced now and hasn't been; the log is only asked when it is due.
pub fn opening_pending(
    opens: Option<Timestamp>,
    lead: SignedDuration,
    now: Timestamp,
    already_sent: impl FnOnce() -> Result<bool, StoreError>,
) -> Result<bool, StoreError> {
    match opens {
        Some(opens) if opening_due(opens, lead, now) => Ok(!already_sent()?),
        _ => Ok(false),
    }
}

/// The tournaments' log lookups: the events' last changes and the notification log.
struct TournamentLog<'w, W>(&'w mut W);

impl<W: Events + Notifications> ChangeLog for TournamentLog<'_, W> {
    fn last_change(&mut self, owner_id: i64, field: &str) -> Result<Option<Timestamp>, StoreError> {
        self.0.events().last_change(owner_id, field)
    }

    fn was_sent(
        &mut self,
        kind: &str,
        owner_id: i64,
        since: Option<Timestamp>,
    ) -> Result<bool, StoreError> {
        self.0.notifications().sent_since(kind, owner_id, since)
    }
}

/// The alerts the clock makes due.
pub struct TimedAlerts<F> {
    uow: F,
    settings: Arc<dyn SettingsRepository>,
    clock: Arc<dyn Clock>,
    also: Vec<Arc<dyn DueAlerts>>,
}

/// What one look at the tournaments goes by.
struct Look<'a> {
    settings: &'a Settings,
    now: Timestamp,
    going: &'a BTreeMap<i64, BTreeSet<i64>>,
}

impl<F> TimedAlerts<F>
where
    F: UnitOfWorkFactory,
    F::Work: Events + Attendance + Notifications,
{
    pub fn new(uow: F, settings: Arc<dyn SettingsRepository>, clock: Arc<dyn Clock>) -> Self {
        Self {
            uow,
            settings,
            clock,
            also: Vec::new(),
        }
    }

    /// The same timed alerts, with `others`' due alerts after the tournaments'.
    pub fn also(self, others: Vec<Arc<dyn DueAlerts>>) -> Self {
        Self {
            also: others,
            ..self
        }
    }

    pub fn due(&self) -> Result<Vec<Alert>, StoreError> {
        let (now, settings) = (self.clock.now(), self.settings.current());
        let mut due = Vec::new();
        {
            let mut work = self.uow.begin()?;
            let titles: BTreeMap<String, String> = work
                .events()
                .pages()?
                .into_iter()
                .map(|p| (p.page.url, p.page.title))
                .collect();
            let going = work.attendance().all()?;
            let look = Look {
                settings: &settings,
                now,
                going: &going,
            };
            for tracked in work.events().regionals()? {
                let title = titles
                    .get(&tracked.regional.page_url)
                    .map_or("", String::as_str);
                let kind = tournament_type(title);
                if tracked.removed_at.is_none()
                    && settings.alerts_for(&tracked.regional.region, kind)
                {
                    due.extend(Self::for_tournament(&mut work, &tracked, kind, &look)?);
                }
            }
        }
        for other in &self.also {
            due.extend(other.due()?);
        }
        if !due.is_empty() {
            tracing::info!(target: TARGET, "{} timed alert(s) due", due.len());
        }
        Ok(due)
    }

    fn for_tournament(
        work: &mut F::Work,
        tracked: &TrackedRegional,
        kind: &str,
        look: &Look<'_>,
    ) -> Result<Vec<Alert>, StoreError> {
        let text = AlertText::shared();
        let tournament = Tournament {
            id: tracked.id,
            regional: &tracked.regional,
            kind,
        };
        let span = parse_date_range(&tracked.regional.date_text);
        let mut found = Vec::new();
        if let Some(days_left) = Self::reminder_due(work, tracked, span, look)? {
            found.push(text.reminder(&tournament, days_left));
        }
        if let Some(opens) = Self::opening_due(work, tracked, span, look)? {
            found.push(text.registration_opening(&tournament, opens));
        }
        Ok(found)
    }

    /// The days left before the tournament when its reminder is due and not sent for its date yet.
    fn reminder_due(
        work: &mut F::Work,
        tracked: &TrackedRegional,
        span: Option<DateRange>,
        look: &Look<'_>,
    ) -> Result<Option<i64>, StoreError> {
        let alerts = &look.settings.alerts;
        let going = look.going.contains_key(&tracked.id);
        let reminds = alerts.reminders && (going || !alerts.reminders_entered_only);
        let Some(span) = span.filter(|_| reminds) else {
            return Ok(None);
        };
        let days_left = i64::from((span.start - local_date(look.now)).get_days());
        if !(0..=look.settings.remind_days_before).contains(&days_left) {
            return Ok(None);
        }
        let mut log = TournamentLog(work);
        let sent = sent_since_change(
            &mut log,
            AlertKind::Reminder,
            (tracked.id, "date_text"),
            look.now,
        )?;
        Ok((!sent).then_some(days_left))
    }

    /// The registration opening when it is to be announced now and hasn't been for its note yet.
    fn opening_due(
        work: &mut F::Work,
        tracked: &TrackedRegional,
        span: Option<DateRange>,
        look: &Look<'_>,
    ) -> Result<Option<Timestamp>, StoreError> {
        let note = &tracked.regional.registration_note;
        if !look.settings.alerts.registration_opening || note.is_empty() {
            return Ok(None);
        }
        let today = local_date(look.now);
        let opens = parse_registration_opening(note, span.map(|span| span.start), today);
        let lead = SignedDuration::from_mins(look.settings.registration_lead_minutes);
        let mut log = TournamentLog(work);
        let sent = || {
            let kind = AlertKind::RegistrationOpening;
            sent_since_change(&mut log, kind, (tracked.id, "registration_note"), look.now)
        };
        let Some(opens) = opens else {
            return Ok(None);
        };
        let due = opening_pending(Some(opens), lead, look.now, sent)?;
        Ok(due.then_some(opens))
    }
}
