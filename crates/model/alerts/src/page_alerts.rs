/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:15.529920
+ Revised: 	2026/12/15 20:24:15.529920
*/

//! Alerts about the event pages of the official site, the first-run summary and the site check's warnings.

use crate::alert::{Alert, AlertKind};
use crate::text::{AlertText, explained};
use bounty_board_core::events::{EventPage, FieldChange, Regional, city_of};
use bounty_board_core::period::parse_period;
use jiff::civil::Date;

/// Last day of `dates` when it is before `today`; `None` if still running (its last day is still on),
/// open-ended or unreadable.
///
/// To the month when the text names no days ("Sep – Oct, 2026", as event pages often say): those pages used to
/// be reported as removed, behind the removals switch, when they had simply ended.
pub fn ended_on(dates: &str, today: Date) -> Option<Date> {
    let period = parse_period(dates)?;
    if period.has_ended(today) {
        period.end
    } else {
        None
    }
}

impl AlertText<'_> {
    /// `locations` are the venues the page itself names (the event list doesn't); `None` when it couldn't be
    /// read. An unknown location is said outright, never left out, so a page the app can't read doesn't pass
    /// unnoticed.
    pub fn new_event(&self, page: &EventPage, locations: Option<&[String]>) -> Alert {
        let mut headline = self.tv(
            "alert.new_event_headline",
            &[("title", &page.title), ("period", &page.period)],
        );
        let lines = match locations {
            None => vec![self.line("location", &self.t("alert.location_unread"))],
            Some([]) => vec![self.line("location", &self.t("alert.location_missing"))],
            Some([venue]) => {
                headline = self.with_place(&headline, &city_of(venue));
                vec![self.line("location", venue)]
            }
            Some(venues) => {
                let count = i64::try_from(venues.len()).unwrap_or(i64::MAX);
                headline = self.with_place(&headline, &self.tr.tn("alert.locations", count, &[]));
                let mut lines = vec![format!("  {}", self.t("alert.line.locations"))];
                lines.extend(venues.iter().map(|venue| format!("    {venue}")));
                lines
            }
        };
        let detail = self.page_detail(&self.t("alert.label.new_event"), page, &lines);
        Alert {
            page_url: Some(page.url.clone()),
            ..Alert::new(AlertKind::NewEvent, headline, detail).linked(&page.url)
        }
    }

    pub fn event_changed(&self, page: &EventPage, changes: &[FieldChange]) -> Alert {
        let heading = self.t("alert.label.event_changed");
        let detail = self.page_detail(&heading, page, &[]) + "\n" + &self.changes_text(changes);
        let headline = self.tv("alert.changed_headline", &[("title", &page.title)]);
        Alert {
            page_url: Some(page.url.clone()),
            ..Alert::new(AlertKind::EventChanged, headline, detail).linked(&page.url)
        }
    }

    /// Said as ENDED when the page's period is over by `today`, the usual reason a page leaves the list.
    pub fn event_removed(&self, page: &EventPage, today: Date) -> Alert {
        let title = [("title", &page.title as &dyn std::fmt::Display)];
        let (headline, heading, why) = match ended_on(&page.period, today) {
            Some(ended) => (
                self.tv("alert.ended_headline", &title),
                self.t("alert.label.event_ended"),
                self.ended_why(ended),
            ),
            None => (
                self.tv("alert.removed_headline", &title),
                self.t("alert.label.event_removed"),
                self.t("alert.removed_why.event"),
            ),
        };
        let detail = self.page_detail(&heading, page, &[]);
        let alert = Alert {
            page_url: Some(page.url.clone()),
            ..Alert::new(AlertKind::EventRemoved, headline, detail).linked(&page.url)
        };
        explained(alert, &why)
    }

    /// First-run message; `upcoming` pairs each tournament with its type.
    pub fn summary(&self, pages: &[EventPage], upcoming: &[(Regional, String)]) -> Alert {
        let mut lines = vec![self.t("alert.summary.intro"), String::new()];
        if upcoming.is_empty() {
            lines.push(format!("  {}", self.t("alert.summary.none")));
        }
        lines.extend(upcoming.iter().map(|(r, kind)| {
            format!(
                "  {:<24} {kind:<18} {}  ({})",
                r.date_text, r.venue, r.organizer
            )
        }));
        lines.extend([String::new(), self.t("alert.summary.pages")]);
        lines.extend(
            pages
                .iter()
                .map(|p| format!("  {} - {}", p.title, p.period)),
        );
        let count = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
        let events = self.tr.tn("alert.summary.events", count(pages.len()), &[]);
        let tournaments = self
            .tr
            .tn("alert.summary.tournaments", count(upcoming.len()), &[]);
        let headline = self.tv(
            "alert.summary.headline",
            &[("events", &events), ("tournaments", &tournaments)],
        );
        Alert::new(AlertKind::Summary, headline, lines.join("\n"))
    }

    pub fn site_warning(&self, problem: &str) -> Alert {
        Alert::new(
            AlertKind::SiteWarning,
            self.t("alert.site_warning"),
            problem,
        )
    }

    /// A tournament page names venues the app couldn't turn into events: its layout is new to the parser.
    pub fn missed_venues(&self, page_title: &str, page_url: &str, missed: i64) -> Alert {
        let venues = self.tr.tn("alert.missed.venues", missed, &[]);
        let detail = self.tv(
            "alert.missed.detail",
            &[
                ("title", &page_title),
                ("venues", &venues),
                ("url", &page_url),
            ],
        );
        let headline = self.tv(
            "alert.missed.headline",
            &[("venues", &venues), ("title", &page_title)],
        );
        Alert {
            page_url: Some(page_url.to_owned()),
            ..Alert::new(AlertKind::SiteWarning, headline, detail).linked(page_url)
        }
    }

    pub fn test(&self) -> Alert {
        Alert::new(
            AlertKind::Test,
            self.t("alert.test_headline"),
            self.t("alert.test_detail"),
        )
    }

    pub(crate) fn with_place(&self, text: &str, place: &str) -> String {
        self.tv("alert.with_place", &[("text", &text), ("place", &place)])
    }

    pub(crate) fn ended_why(&self, ended: Date) -> String {
        let date = self.date(ended, "date");
        self.tv("alert.ended_why", &[("date", &date)])
    }

    /// `extra` holds whole indented lines, shown before the URL.
    fn page_detail(&self, heading: &str, page: &EventPage, extra: &[String]) -> String {
        let mut lines = vec![
            format!("{heading}: {}", page.title),
            self.line("type", &page.kind),
            self.line("period", &page.period),
        ];
        lines.extend_from_slice(extra);
        lines.push(format!("  {}", page.url));
        lines.join("\n")
    }
}
