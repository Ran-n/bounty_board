/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:21.142531
+ Revised: 	2026/12/15 20:24:21.142531
*/

//! Alerts about the tournaments a tournament page lists (Regionals, Treasure Cups, Extra Grand Battles).

use crate::alert::{Alert, AlertKind, Restored, Tournament};
use crate::page_alerts::ended_on;
use crate::text::{AlertText, explained};
use bounty_board_core::events::{FieldChange, city_of};
use jiff::Timestamp;
use jiff::civil::Date;

impl AlertText<'_> {
    pub fn new_regional(&self, tournament: &Tournament<'_>) -> Alert {
        let heading = self.typed("alert.label.new_tournament", tournament);
        self.tournament_alert(AlertKind::NewRegional, &heading, tournament)
    }

    pub fn regional_changed(
        &self,
        tournament: &Tournament<'_>,
        changes: &[FieldChange],
        restored: Restored,
    ) -> Alert {
        let heading = match restored {
            Restored::Yes => self.t("alert.label.back"),
            Restored::No => self.typed("alert.label.tournament_changed", tournament),
        };
        let alert = self.tournament_alert(AlertKind::RegionalChanged, &heading, tournament);
        if changes.is_empty() {
            return alert;
        }
        let detail = alert.detail.clone() + "\n" + &self.changes_text(changes);
        Alert { detail, ..alert }
    }

    /// Said as ENDED when its dates are over by `today`; otherwise REMOVED, with what that can mean.
    pub fn regional_removed(&self, tournament: &Tournament<'_>, today: Date) -> Alert {
        let (heading, why) = match ended_on(&tournament.regional.date_text, today) {
            Some(ended) => (
                self.typed("alert.label.tournament_ended", tournament),
                self.ended_why(ended),
            ),
            None => (
                self.typed("alert.label.tournament_removed", tournament),
                self.t("alert.removed_why.tournament"),
            ),
        };
        let alert = self.tournament_alert(AlertKind::RegionalRemoved, &heading, tournament);
        explained(alert, &why)
    }

    pub fn reminder(&self, tournament: &Tournament<'_>, days_left: i64) -> Alert {
        let when = self.when(days_left);
        let heading = self.tv("alert.label.soon", &[("when", &when)]);
        self.tournament_alert(AlertKind::Reminder, &heading, tournament)
    }

    pub fn registration_opening(&self, tournament: &Tournament<'_>, opens_at: Timestamp) -> Alert {
        let when = self.local(opens_at, "day_month_time");
        let heading = self.tv("alert.label.registration_opens", &[("when", &when)]);
        self.tournament_alert(AlertKind::RegistrationOpening, &heading, tournament)
    }

    /// A `{type}` heading with the tournament's type upper case ("NEW TREASURE CUP").
    fn typed(&self, key: &str, tournament: &Tournament<'_>) -> String {
        let kind = tournament.kind.to_uppercase();
        self.tv(key, &[("type", &kind)])
    }

    fn tournament_alert(
        &self,
        kind: AlertKind,
        heading: &str,
        tournament: &Tournament<'_>,
    ) -> Alert {
        let r = tournament.regional;
        let mut lines = vec![
            format!(
                "{heading} [{}] {} - {}",
                r.region, tournament.kind, r.organizer
            ),
            self.line("date", &r.date_text),
            self.line("venue", &r.venue),
        ];
        if !r.registration_note.is_empty() {
            lines.push(self.line("note", &r.registration_note));
        }
        lines.extend([
            self.line("registration", &r.link),
            self.line("info", &r.page_url),
        ]);
        let headline = format!("{heading}: {} - {}", r.date_text, city_of(&r.venue));
        Alert {
            regional_id: Some(tournament.id),
            ..Alert::new(kind, headline, lines.join("\n")).linked(&r.link)
        }
    }
}
