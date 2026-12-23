/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:15.325072
+ Revised: 	2026/12/15 20:24:15.325072
*/

//! Port: the notification log, every alert as it was sent and how each channel delivered it.

use bounty_board_core::store::StoreError;
use jiff::Timestamp;

/// An alert to log.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NewNotification {
    pub kind: String,
    pub title: String,
    pub body: String,
    pub link: String,
    pub regional_id: Option<i64>,
    pub page_url: Option<String>,
    pub store_event_id: Option<i64>,
    pub product_id: Option<i64>,
}

/// How one channel delivered one alert: its name (`email`, `email → #3`), whether it went out, and why not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub channel: String,
    pub ok: bool,
    /// Why it failed, in words for the user; empty when it went out.
    pub error: String,
}

impl Delivery {
    /// A delivery that went out.
    pub fn sent(channel: impl Into<String>) -> Self {
        Self {
            channel: channel.into(),
            ok: true,
            error: String::new(),
        }
    }

    /// A delivery that failed, saying why.
    pub fn failed(channel: impl Into<String>, error: impl Into<String>) -> Self {
        Self {
            channel: channel.into(),
            ok: false,
            error: error.into(),
        }
    }
}

/// A logged alert with its deliveries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationRecord {
    pub id: i64,
    pub created_at: Timestamp,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub link: String,
    pub read: bool,
    /// By channel name.
    pub deliveries: Vec<Delivery>,
}

/// The log of alerts.
pub trait NotificationLog {
    /// Logs an alert; returns its ID.
    fn add(&mut self, notification: &NewNotification, now: Timestamp) -> Result<i64, StoreError>;

    /// Records how a channel delivered the alert; a second delivery on the same channel replaces the first.
    fn add_delivery(
        &mut self,
        notification_id: i64,
        delivery: &Delivery,
        now: Timestamp,
    ) -> Result<(), StoreError>;

    /// Whether an alert of `kind` about the tournament was logged at or after `since` (ever, when `None`).
    fn sent_since(
        &mut self,
        kind: &str,
        regional_id: i64,
        since: Option<Timestamp>,
    ) -> Result<bool, StoreError>;

    /// The same, about a store event.
    fn sent_for_store_event(
        &mut self,
        kind: &str,
        event_id: i64,
        since: Option<Timestamp>,
    ) -> Result<bool, StoreError>;

    /// The same, about an event page.
    fn sent_for_page(
        &mut self,
        kind: &str,
        page_url: &str,
        since: Option<Timestamp>,
    ) -> Result<bool, StoreError>;

    /// The same, about a product.
    fn sent_for_product(
        &mut self,
        kind: &str,
        product_id: i64,
        since: Option<Timestamp>,
    ) -> Result<bool, StoreError>;

    /// The latest `limit` alerts, newest first.
    fn recent(&mut self, limit: usize) -> Result<Vec<NotificationRecord>, StoreError>;

    fn unread_count(&mut self) -> Result<i64, StoreError>;

    /// Marks every unread alert read; returns how many there were.
    fn mark_all_read(&mut self, now: Timestamp) -> Result<i64, StoreError>;
}

/// A unit of work with the notification log (Python's `uow.notifications`).
pub trait Notifications {
    fn notifications(&mut self) -> &mut dyn NotificationLog;
}
