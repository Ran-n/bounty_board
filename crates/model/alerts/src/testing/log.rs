/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:17.406275
+ Revised: 	2026/12/15 20:24:17.406275
*/

//! The notification log in memory, kept as the database keeps it: IDs in order, one delivery per channel.

use crate::log::{Delivery, NewNotification, NotificationLog, NotificationRecord};
use bounty_board_core::store::StoreError;
use jiff::Timestamp;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    created_at: Timestamp,
    notification: NewNotification,
    read_at: Option<Timestamp>,
    deliveries: BTreeMap<String, Delivery>,
}

/// Every logged alert by ID, with its deliveries by channel.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryNotificationLog {
    rows: BTreeMap<i64, Row>,
}

impl MemoryNotificationLog {
    /// Whether an alert of `kind` that `about` picks was logged at or after `since` (ever, when `None`).
    fn sent(
        &self,
        kind: &str,
        about: impl Fn(&NewNotification) -> bool,
        since: Option<Timestamp>,
    ) -> bool {
        self.rows.values().any(|row| {
            row.notification.kind == kind
                && about(&row.notification)
                && since.is_none_or(|since| row.created_at >= since)
        })
    }
}

impl NotificationLog for MemoryNotificationLog {
    fn add(&mut self, notification: &NewNotification, now: Timestamp) -> Result<i64, StoreError> {
        let id = self.rows.keys().next_back().map_or(1, |last| last + 1);
        let row = Row {
            created_at: now,
            notification: notification.clone(),
            read_at: None,
            deliveries: BTreeMap::new(),
        };
        self.rows.insert(id, row);
        Ok(id)
    }

    fn add_delivery(
        &mut self,
        notification_id: i64,
        delivery: &Delivery,
        _now: Timestamp,
    ) -> Result<(), StoreError> {
        let row = self
            .rows
            .get_mut(&notification_id)
            .ok_or_else(|| StoreError::Missing(format!("notification {notification_id}")))?;
        row.deliveries
            .insert(delivery.channel.clone(), delivery.clone());
        Ok(())
    }

    fn sent_since(
        &mut self,
        kind: &str,
        regional_id: i64,
        since: Option<Timestamp>,
    ) -> Result<bool, StoreError> {
        Ok(self.sent(kind, |n| n.regional_id == Some(regional_id), since))
    }

    fn sent_for_store_event(
        &mut self,
        kind: &str,
        event_id: i64,
        since: Option<Timestamp>,
    ) -> Result<bool, StoreError> {
        Ok(self.sent(kind, |n| n.store_event_id == Some(event_id), since))
    }

    fn sent_for_page(
        &mut self,
        kind: &str,
        page_url: &str,
        since: Option<Timestamp>,
    ) -> Result<bool, StoreError> {
        Ok(self.sent(kind, |n| n.page_url.as_deref() == Some(page_url), since))
    }

    fn sent_for_product(
        &mut self,
        kind: &str,
        product_id: i64,
        since: Option<Timestamp>,
    ) -> Result<bool, StoreError> {
        Ok(self.sent(kind, |n| n.product_id == Some(product_id), since))
    }

    fn recent(&mut self, limit: usize) -> Result<Vec<NotificationRecord>, StoreError> {
        let records = self
            .rows
            .iter()
            .rev()
            .take(limit)
            .map(|(id, row)| NotificationRecord {
                id: *id,
                created_at: row.created_at,
                kind: row.notification.kind.clone(),
                title: row.notification.title.clone(),
                body: row.notification.body.clone(),
                link: row.notification.link.clone(),
                read: row.read_at.is_some(),
                deliveries: row.deliveries.values().cloned().collect(),
            });
        Ok(records.collect())
    }

    fn unread_count(&mut self) -> Result<i64, StoreError> {
        let unread = self
            .rows
            .values()
            .filter(|row| row.read_at.is_none())
            .count();
        Ok(i64::try_from(unread).unwrap_or(i64::MAX))
    }

    fn mark_all_read(&mut self, now: Timestamp) -> Result<i64, StoreError> {
        let mut marked = 0;
        for row in self.rows.values_mut().filter(|row| row.read_at.is_none()) {
            row.read_at = Some(now);
            marked += 1;
        }
        Ok(marked)
    }
}
