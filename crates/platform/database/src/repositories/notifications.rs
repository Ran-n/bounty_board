/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:15.623670
+ Revised: 	2026/12/20 00:11:08.057400
*/

//! Sent notifications and their per-channel delivery results (Python's `SqlNotificationLog`).

use super::{exec, rows, run, value};
use crate::Work;
use crate::time::Utc;
use bounty_board_alerts::log::{Delivery, NewNotification, NotificationLog, NotificationRecord};
use bounty_board_core::store::StoreError;
use jiff::Timestamp;
use rusqlite::{Connection, ToSql, params};
use std::collections::BTreeMap;

impl NotificationLog for Work {
    fn add(&mut self, notification: &NewNotification, now: Timestamp) -> Result<i64, StoreError> {
        let n = notification;
        let connection = self.writing()?;
        run(
            connection,
            "INSERT INTO notification (created_at, kind, title, body, link, regional_id, page_url, store_event_id, \
             product_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                Utc(now),
                n.kind,
                n.title,
                n.body,
                n.link,
                n.regional_id,
                n.page_url,
                n.store_event_id,
                n.product_id
            ],
        )
        .map(|_| connection.last_insert_rowid())
    }

    fn add_delivery(
        &mut self,
        notification_id: i64,
        delivery: &Delivery,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let connection = self.writing()?;
        exec(
            connection,
            "INSERT INTO delivery (notification_id, channel, ok, error, attempted_at) VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT (notification_id, channel) DO UPDATE SET ok = excluded.ok, error = excluded.error, \
             attempted_at = excluded.attempted_at",
            params![
                notification_id,
                delivery.channel,
                delivery.ok,
                delivery.error,
                Utc(now)
            ],
        )
    }

    fn sent_since(
        &mut self,
        kind: &str,
        regional_id: i64,
        since: Option<Timestamp>,
    ) -> Result<bool, StoreError> {
        sent(
            self.reading(),
            About::new("regional_id", &regional_id),
            kind,
            since,
        )
    }

    fn sent_for_store_event(
        &mut self,
        kind: &str,
        event_id: i64,
        since: Option<Timestamp>,
    ) -> Result<bool, StoreError> {
        sent(
            self.reading(),
            About::new("store_event_id", &event_id),
            kind,
            since,
        )
    }

    fn sent_for_page(
        &mut self,
        kind: &str,
        page_url: &str,
        since: Option<Timestamp>,
    ) -> Result<bool, StoreError> {
        sent(
            self.reading(),
            About::new("page_url", &page_url),
            kind,
            since,
        )
    }

    fn sent_for_product(
        &mut self,
        kind: &str,
        product_id: i64,
        since: Option<Timestamp>,
    ) -> Result<bool, StoreError> {
        sent(
            self.reading(),
            About::new("product_id", &product_id),
            kind,
            since,
        )
    }

    fn recent(&mut self, limit: usize) -> Result<Vec<NotificationRecord>, StoreError> {
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let connection = self.reading();
        // The alerts first: a delivery is never committed before its alert, so each one read here finds its own.
        let mut alerts = rows(
            connection,
            "SELECT id, created_at, kind, title, body, link, read_at IS NOT NULL FROM notification \
             ORDER BY id DESC LIMIT ?1",
            [limit],
            |row| {
                Ok(NotificationRecord {
                    id: row.get(0)?,
                    created_at: row.get::<_, Utc>(1)?.0,
                    kind: row.get(2)?,
                    title: row.get(3)?,
                    body: row.get(4)?,
                    link: row.get(5)?,
                    read: row.get(6)?,
                    deliveries: Vec::new(),
                })
            },
        )?;
        let mut deliveries = deliveries(connection, &alerts)?;
        for alert in &mut alerts {
            alert.deliveries = deliveries.remove(&alert.id).unwrap_or_default();
        }
        Ok(alerts)
    }

    fn unread_count(&mut self) -> Result<i64, StoreError> {
        value(
            self.reading(),
            "SELECT count(*) FROM notification WHERE read_at IS NULL",
            [],
        )
    }

    fn mark_all_read(&mut self, now: Timestamp) -> Result<i64, StoreError> {
        let connection = self.writing()?;
        let sql = "UPDATE notification SET read_at = ?1 WHERE read_at IS NULL";
        let marked = run(connection, sql, [Utc(now)]);
        marked.map(|count| i64::try_from(count).unwrap_or(i64::MAX))
    }
}

/// What an alert is about: the reference column, and the value it holds.
struct About<'a> {
    column: &'static str,
    value: &'a dyn ToSql,
}

impl<'a> About<'a> {
    fn new(column: &'static str, value: &'a dyn ToSql) -> Self {
        Self { column, value }
    }
}

/// Whether an alert of `kind` about `about` was logged at or after `since` (ever, when `None`).
fn sent(
    connection: &Connection,
    about: About<'_>,
    kind: &str,
    since: Option<Timestamp>,
) -> Result<bool, StoreError> {
    let About {
        column,
        value: about,
    } = about;
    let sql = format!("SELECT count(*) FROM notification WHERE kind = ?1 AND {column} = ?2");
    let count: Result<i64, StoreError> = match since {
        None => value(connection, &sql, params![kind, about]),
        Some(since) => {
            let sql = format!("{sql} AND created_at >= ?3");
            value(connection, &sql, params![kind, about, Utc(since)])
        }
    };
    count.map(|count| count > 0)
}

/// The deliveries of `alerts` (newest first, none skipped), by alert, each alert's by channel.
fn deliveries(
    connection: &Connection,
    alerts: &[NotificationRecord],
) -> Result<BTreeMap<i64, Vec<Delivery>>, StoreError> {
    let (Some(newest), Some(oldest)) = (alerts.first(), alerts.last()) else {
        return Ok(BTreeMap::new());
    };
    let found = rows(
        connection,
        "SELECT notification_id, channel, ok, error FROM delivery \
         WHERE notification_id BETWEEN ?1 AND ?2 ORDER BY channel",
        [oldest.id, newest.id],
        |row| {
            let delivery = Delivery {
                channel: row.get(1)?,
                ok: row.get(2)?,
                error: row.get(3)?,
            };
            Ok((row.get::<_, i64>(0)?, delivery))
        },
    );
    found.map(|found| {
        let mut by_alert: BTreeMap<i64, Vec<Delivery>> = BTreeMap::new();
        for (id, delivery) in found {
            by_alert.entry(id).or_default().push(delivery);
        }
        by_alert
    })
}
