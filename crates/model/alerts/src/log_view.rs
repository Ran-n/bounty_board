/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:40:42.979424
+ Revised: 	2026/12/21 01:40:42.979424
*/

//! The Alerts tab's rules, which draw nothing (the Python app's `ui/views/alerts.py`): the mark and colour of each kind
//! of alert, which entries are open, and how a delivery reads on its chip.

use crate::{
    alert::AlertKind,
    delivery_words::{PlayerNames, channel_label_in},
    log::{Delivery, NotificationRecord},
};
use bounty_board_core::words::remembered;
use bounty_board_i18n::Translator;
use std::collections::BTreeSet;

/// The mark beside an alert, after the Material icon the window draws for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AlertMark {
    FiberNew,
    EditCalendar,
    EventBusy,
    Alarm,
    HowToReg,
    Warning,
    Storefront,
    AlarmOn,
    NewReleases,
    Edit,
    ShoppingBag,
    /// The summary, the test and kinds from a newer version.
    Notifications,
}

/// The colour of a mark, as the badges have them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AlertTone {
    New,
    Changed,
    Removed,
    Soon,
    Info,
    Danger,
}

/// How an alert of a kind is marked; no tone is the dim text colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KindLook {
    pub mark: AlertMark,
    pub tone: Option<AlertTone>,
}

/// What the summary, the test and a kind from a newer version show.
pub const PLAIN_LOOK: KindLook = KindLook {
    mark: AlertMark::Notifications,
    tone: None,
};

impl AlertKind {
    /// The kind's own mark; `None` for the summary and the test, which get [`PLAIN_LOOK`].
    pub fn look(self) -> Option<KindLook> {
        use AlertMark as M;
        use AlertTone as T;
        let (mark, tone) = match self {
            Self::NewEvent | Self::NewRegional => (M::FiberNew, T::New),
            Self::EventChanged | Self::RegionalChanged | Self::StoreEventChanged => {
                (M::EditCalendar, T::Changed)
            }
            Self::EventRemoved
            | Self::RegionalRemoved
            | Self::StoreEventCancelled
            | Self::StoreEventRemoved => (M::EventBusy, T::Removed),
            Self::Reminder | Self::StoreReminder | Self::ProductReleaseSoon => (M::Alarm, T::Soon),
            Self::RegistrationOpening | Self::StoreRegistrationOpening => (M::HowToReg, T::Info),
            Self::SiteWarning => (M::Warning, T::Danger),
            Self::NewStoreEvent => (M::Storefront, T::New),
            Self::AutoEntry => (M::AlarmOn, T::New),
            Self::NewProduct => (M::NewReleases, T::New),
            Self::ProductChanged => (M::Edit, T::Changed),
            Self::ProductReleased => (M::ShoppingBag, T::Info),
            Self::Summary | Self::Test => return None,
        };
        Some(KindLook {
            mark,
            tone: Some(tone),
        })
    }
}

/// How the alert logged as `kind` is marked: its kind's look, else the plain one.
pub fn look_of(kind: &str) -> KindLook {
    AlertKind::from_value(kind)
        .and_then(AlertKind::look)
        .unwrap_or(PLAIN_LOOK)
}

/// Whether "Mark all read" has anything to do.
pub fn anything_unread(records: &[NotificationRecord]) -> bool {
    records.iter().any(|record| !record.read)
}

/// The entries opened in place to show their full text, remembered between runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenAlerts(BTreeSet<i64>);

impl OpenAlerts {
    /// The entries left open last time.
    pub fn new(saved: &[i64]) -> Self {
        Self(saved.iter().copied().collect())
    }

    pub fn is_open(&self, id: i64) -> bool {
        self.0.contains(&id)
    }

    /// Open the entry, or close it when it was.
    pub fn toggle(&mut self, id: i64) {
        if !self.0.remove(&id) {
            self.0.insert(id);
        }
    }

    /// What to save: those still in the log once it was read (`existing`), or all of them while it was not.
    pub fn remembered(&self, existing: Option<&BTreeSet<i64>>) -> Vec<i64> {
        remembered(self.0.iter().copied(), existing)
    }
}

/// What a delivery's chip says: the channel in words, and whether it went out.
pub fn delivery_chip_in(
    translator: &Translator,
    delivery: &Delivery,
    names: &PlayerNames,
) -> String {
    let outcome = if delivery.ok { '✓' } else { '✗' };
    format!(
        "{} {outcome}",
        channel_label_in(translator, &delivery.channel, names)
    )
}

/// What the chip says under the pointer: that it was delivered, or why not.
pub fn delivery_hint_in(translator: &Translator, delivery: &Delivery) -> String {
    if delivery.ok {
        translator.t("alerts.delivered", &[])
    } else {
        delivery.error.clone()
    }
}

/// [`delivery_chip_in`] in the language in use.
pub fn delivery_chip(delivery: &Delivery, names: &PlayerNames) -> String {
    delivery_chip_in(bounty_board_i18n::shared(), delivery, names)
}

/// [`delivery_hint_in`] in the language in use.
pub fn delivery_hint(delivery: &Delivery) -> String {
    delivery_hint_in(bounty_board_i18n::shared(), delivery)
}
