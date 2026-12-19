/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:17.293473
+ Revised: 	2026/12/15 20:24:17.293473
*/

//! Alerts about the store events read from Bandai TCG+.

use crate::alert::{Alert, AlertKind, Restored, Timing};
use crate::text::{AlertText, explained};
use bounty_board_core::events::FieldChange;
use bounty_board_stores::store_events::StoreEvent;

/// How the automatic entry of the players armed for a store event went.
#[derive(Debug, Clone, Copy)]
pub struct AutoEntryOutcome<'a> {
    /// One line per player, as the entries wrote them.
    pub lines: &'a [String],
    /// The players it entered (or tried to), who get the alert at their own address.
    pub player_ids: &'a [i64],
    /// Late when the app wasn't running at the opening and entered them when it was back.
    pub timing: Timing,
}

impl AlertText<'_> {
    pub fn new_store_event(&self, event: &StoreEvent) -> Alert {
        let heading = self.t("alert.label.new_store_event");
        self.store_alert(AlertKind::NewStoreEvent, &heading, event)
    }

    pub fn store_event_changed(
        &self,
        event: &StoreEvent,
        changes: &[FieldChange],
        restored: Restored,
    ) -> Alert {
        if event.cancelled && changes.iter().any(|change| change.field == "cancelled") {
            let heading = self.t("alert.label.cancelled");
            return self.store_alert(AlertKind::StoreEventCancelled, &heading, event);
        }
        let heading = match restored {
            Restored::Yes => self.t("alert.label.back"),
            Restored::No => self.t("alert.label.changed"),
        };
        let alert = self.store_alert(AlertKind::StoreEventChanged, &heading, event);
        if changes.is_empty() {
            return alert;
        }
        let detail = alert.detail.clone() + "\n" + &self.changes_text(changes);
        Alert { detail, ..alert }
    }

    pub fn store_event_removed(&self, event: &StoreEvent) -> Alert {
        let alert = self.store_alert(
            AlertKind::StoreEventRemoved,
            &self.t("alert.label.removed"),
            event,
        );
        explained(alert, &self.t("alert.removed_why.store_event"))
    }

    pub fn store_reminder(&self, event: &StoreEvent, days_left: i64) -> Alert {
        let when = self.when(days_left);
        let heading = self.tv("alert.label.soon", &[("when", &when)]);
        self.store_alert(AlertKind::StoreReminder, &heading, event)
    }

    pub fn store_registration_opening(&self, event: &StoreEvent) -> Alert {
        let heading = match event.registration_opens_at {
            Some(opens) => {
                let when = self.local(opens, "day_month_time");
                self.tv("alert.label.registration_opens", &[("when", &when)])
            }
            None => self.t("alert.label.registration_open"),
        };
        self.store_alert(AlertKind::StoreRegistrationOpening, &heading, event)
    }

    /// How the automatic entry of the armed players went, one line each.
    pub fn auto_entry(&self, event: &StoreEvent, outcome: &AutoEntryOutcome<'_>) -> Alert {
        let alert = self.store_alert(
            AlertKind::AutoEntry,
            &self.t("alert.label.auto_entry"),
            event,
        );
        let mut lines = vec![alert.detail.clone()];
        if outcome.timing == Timing::Late {
            lines.push(format!("  {}", self.t("entry.auto_late")));
        }
        lines.extend(outcome.lines.iter().map(|line| format!("  {line}")));
        Alert {
            detail: lines.join("\n"),
            player_ids: outcome.player_ids.to_vec(),
            ..alert
        }
    }

    fn store_alert(&self, kind: AlertKind, heading: &str, event: &StoreEvent) -> Alert {
        let starts = event.starts_at.datetime();
        let mut lines = vec![
            format!("{heading}: {} - {}", event.store_name, event.series),
            self.line("when", &self.date(starts, "weekday_date_time")),
            self.line("where", &event.address),
        ];
        let fee = self.fee(event.entry_fee.as_ref());
        if !fee.is_empty() {
            lines.push(self.line("entry", &fee));
        }
        if let Some(capacity) = event.capacity {
            let mut places = capacity.to_string();
            if event.lottery {
                places = format!("{places} {}", self.t("alert.lottery_note"));
            }
            lines.push(self.line("places", &places));
        }
        if let Some(opens) = event.registration_opens_at {
            lines.push(self.line("registration_opens", &self.local(opens, "day_month_time")));
        }
        lines.push(format!("  TCG+: {}", event.link()));
        let headline = format!(
            "{heading}: {} {}",
            event.store_name,
            self.date(starts, "day_month_time")
        );
        Alert {
            store_event_id: Some(event.id),
            ..Alert::new(kind, headline, lines.join("\n")).linked(event.link())
        }
    }
}
