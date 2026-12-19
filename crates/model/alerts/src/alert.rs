/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:15.030900
+ Revised: 	2026/12/15 20:24:15.030900
*/

//! Alerts: what the watcher has to tell the user, before any channel formats it. Written in the language in use
//! when the alert is made; the notification log keeps that text as it was sent.

use bounty_board_core::events::Regional;

/// What an alert is about; its [`AlertKind::value`] is what the notification log stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AlertKind {
    NewEvent,
    EventChanged,
    EventRemoved,
    NewRegional,
    RegionalChanged,
    RegionalRemoved,
    Reminder,
    RegistrationOpening,
    NewStoreEvent,
    StoreEventChanged,
    StoreEventCancelled,
    StoreEventRemoved,
    StoreReminder,
    StoreRegistrationOpening,
    AutoEntry,
    NewProduct,
    ProductChanged,
    ProductReleaseSoon,
    ProductReleased,
    Summary,
    SiteWarning,
    Test,
}

impl AlertKind {
    /// Every kind, in the order Python's `AlertKind` lists them.
    pub const ALL: [Self; 22] = [
        Self::NewEvent,
        Self::EventChanged,
        Self::EventRemoved,
        Self::NewRegional,
        Self::RegionalChanged,
        Self::RegionalRemoved,
        Self::Reminder,
        Self::RegistrationOpening,
        Self::NewStoreEvent,
        Self::StoreEventChanged,
        Self::StoreEventCancelled,
        Self::StoreEventRemoved,
        Self::StoreReminder,
        Self::StoreRegistrationOpening,
        Self::AutoEntry,
        Self::NewProduct,
        Self::ProductChanged,
        Self::ProductReleaseSoon,
        Self::ProductReleased,
        Self::Summary,
        Self::SiteWarning,
        Self::Test,
    ];

    /// The name the notification log stores (`new_event`, `store_reminder`…).
    pub fn value(self) -> &'static str {
        match self {
            Self::NewEvent => "new_event",
            Self::EventChanged => "event_changed",
            Self::EventRemoved => "event_removed",
            Self::NewRegional => "new_regional",
            Self::RegionalChanged => "regional_changed",
            Self::RegionalRemoved => "regional_removed",
            Self::Reminder => "reminder",
            Self::RegistrationOpening => "registration_opening",
            Self::NewStoreEvent => "new_store_event",
            Self::StoreEventChanged => "store_event_changed",
            Self::StoreEventCancelled => "store_event_cancelled",
            Self::StoreEventRemoved => "store_event_removed",
            Self::StoreReminder => "store_reminder",
            Self::StoreRegistrationOpening => "store_registration_opening",
            Self::AutoEntry => "auto_entry",
            Self::NewProduct => "new_product",
            Self::ProductChanged => "product_changed",
            Self::ProductReleaseSoon => "product_release_soon",
            Self::ProductReleased => "product_released",
            Self::Summary => "summary",
            Self::SiteWarning => "site_warning",
            Self::Test => "test",
        }
    }

    /// The kind the notification log calls `value`; `None` for a name no kind has.
    pub fn from_value(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.value() == value)
    }
}

/// One alert: its words and what it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    pub kind: AlertKind,
    pub headline: String,
    pub detail: String,
    pub link: String,
    pub regional_id: Option<i64>,
    pub page_url: Option<String>,
    pub store_event_id: Option<i64>,
    pub product_id: Option<i64>,
    /// URL of a picture of what the alert is about (a product's; a tournament page's prize, filled in by
    /// `AlertPictures`); empty when there is none.
    pub image: String,
    /// Players the alert is about besides the events they're in: those armed for an `AUTO_ENTRY`. Not logged.
    pub player_ids: Vec<i64>,
}

impl Alert {
    /// An alert about nothing in particular, with no link.
    pub fn new(kind: AlertKind, headline: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            kind,
            headline: headline.into(),
            detail: detail.into(),
            link: String::new(),
            regional_id: None,
            page_url: None,
            store_event_id: None,
            product_id: None,
            image: String::new(),
            player_ids: Vec::new(),
        }
    }

    /// The same alert, linking to `link`.
    pub fn linked(self, link: impl Into<String>) -> Self {
        Self {
            link: link.into(),
            ..self
        }
    }
}

/// Whether something changed is back on the list after being marked removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restored {
    Yes,
    No,
}

impl From<bool> for Restored {
    fn from(restored: bool) -> Self {
        if restored { Self::Yes } else { Self::No }
    }
}

/// Whether an automatic entry was made at the opening, or late because the app wasn't running then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timing {
    OnTime,
    Late,
}

/// A tournament an alert is about: its stored ID, what was read, and its type (Regional, Treasure Cup…).
#[derive(Debug, Clone, Copy)]
pub struct Tournament<'a> {
    pub id: i64,
    pub regional: &'a Regional,
    pub kind: &'a str,
}

impl<'a> Tournament<'a> {
    /// A Regional (the type of most tournament pages).
    pub fn regional(id: i64, regional: &'a Regional) -> Self {
        Self {
            id,
            regional,
            kind: bounty_board_core::events::REGIONAL,
        }
    }

    /// The same tournament, of type `kind`.
    pub fn of_kind(self, kind: &'a str) -> Self {
        Self { kind, ..self }
    }
}
