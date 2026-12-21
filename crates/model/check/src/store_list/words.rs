/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:35.435077
+ Revised: 	2026/12/21 02:15:35.435077
*/

//! How the Stores tab words what it shows: day titles, a card's badges, the count, why nothing is listed, a store's
//! facts and whether its events alert.

use super::Nothing;
use crate::board::StoreEventView;
use bounty_board_core::words::Words;
use bounty_board_i18n::{Moment, Translator};
use bounty_board_settings::StoreEventSettings;
use bounty_board_stores::StoreEvent;
use jiff::civil::Date;
use jiff::tz::TimeZone;

const TARGET: &str = "bounty_board::store_list";

/// Whether a store's events alert, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlertNote {
    /// Events of this type don't alert.
    KindOff(String),
    Favourite,
    /// Within the alert distance, in km.
    Near(i64),
    /// No alert distance: only favourite stores alert.
    FavouritesOnly,
    /// Farther than the alert distance, in km.
    Far(i64),
}

/// Whether the events of `view`'s store and type alert, as `stores` (the settings) say.
pub fn alert_note(stores: &StoreEventSettings, view: &StoreEventView) -> AlertNote {
    let kind = view.event.kind();
    if !stores.kind_alerts(&kind) {
        return AlertNote::KindOff(kind);
    }
    if view.favourite {
        return AlertNote::Favourite;
    }
    if stores.near_enough(view.event.store_id, view.distance_km) {
        return AlertNote::Near(stores.alert_radius_km);
    }
    if stores.alert_radius_km == 0 {
        return AlertNote::FavouritesOnly;
    }
    AlertNote::Far(stores.alert_radius_km)
}

/// The words of one language, with moments on one clock.
pub struct StoreWords<'a> {
    pub(super) tr: &'a Translator,
    pub(super) zone: TimeZone,
}

impl<'a> StoreWords<'a> {
    pub fn new(tr: &'a Translator, zone: TimeZone) -> Self {
        Self { tr, zone }
    }

    pub(super) fn words(&self) -> Words<'a> {
        Words::new(self.tr, self.zone.clone())
    }

    pub(super) fn t(&self, key: &str) -> String {
        self.tr.t(key, &[])
    }

    /// `moment` in the language's `style`; its plain date, and a line in the log, where the style can't show it.
    pub(super) fn written(&self, moment: Moment, style: &str) -> String {
        self.tr.format_date(moment, style).unwrap_or_else(|error| {
            tracing::error!(target: TARGET, "a date can't be shown in {style}: {error}");
            moment.date().to_string()
        })
    }

    /// A day's title: "Today · Sun 04 Oct", "Tomorrow · Mon 05 Oct", then "Tuesday 06 October".
    pub fn day_title(&self, day: Date, today: Date) -> String {
        let named = match (day - today).get_days() {
            0 => "stores.today",
            1 => "stores.tomorrow",
            _ => return self.written(day.into(), "weekday_long"),
        };
        let (name, day) = (self.t(named), self.written(day.into(), "weekday_day_month"));
        self.tr
            .t("stores.day_named", &[("name", &name), ("day", &day)])
    }

    /// When the event starts, in the store's own time: "Saturday 17:00".
    pub fn starts(&self, event: &StoreEvent) -> String {
        self.written(event.starts_at.datetime().into(), "weekday_time")
    }

    /// The month of its start, as the date block shows it.
    pub fn month(&self, event: &StoreEvent) -> String {
        self.written(event.starts_at.datetime().into(), "month")
            .to_uppercase()
    }

    /// "2 of 3 store events".
    pub fn count(&self, shown: usize, total: usize) -> String {
        let total = i64::try_from(total).unwrap_or(i64::MAX);
        let total = self.tr.tn("count.store_events", total, &[]);
        self.tr
            .t("count.of", &[("shown", &shown), ("total", &total)])
    }

    /// Why nothing is listed.
    pub fn nothing(&self, nothing: Nothing) -> String {
        match nothing {
            Nothing::Off => self.t("stores.off"),
            Nothing::NeedsHome => self.t("stores.needs_home"),
            Nothing::NoneWithin(km) => self.tr.t("stores.empty", &[("km", &km)]),
            Nothing::NobodyRegistered => self.t("entry.filter.empty"),
            Nothing::NoMatch => self.t("stores.no_match"),
        }
    }

    /// A store event type as shown: the official names stay, "Other" is translated.
    pub fn kind(&self, kind: &str) -> String {
        self.words().store_kind(kind)
    }

    pub fn alert_note(&self, note: &AlertNote) -> String {
        match note {
            AlertNote::KindOff(kind) => {
                let kind = self.kind(kind);
                self.tr.t("stores.alerts_kind_off", &[("type", &kind)])
            }
            AlertNote::Favourite => self.t("stores.alerts_favourite"),
            AlertNote::Near(km) => self.tr.t("stores.alerts_near", &[("km", km)]),
            AlertNote::FavouritesOnly => self.t("stores.alerts_favourites_only"),
            AlertNote::Far(km) => self.tr.t("stores.alerts_far", &[("km", km)]),
        }
    }

    /// "Within 25 km", beside the slider.
    pub fn radius(&self, km: i64) -> String {
        self.tr.t("stores.radius", &[("km", &km)])
    }

    /// The hint of the button back to the radius in Settings.
    pub fn radius_reset(&self, km: i64) -> String {
        self.tr.t("stores.radius_reset", &[("km", &km)])
    }
}
