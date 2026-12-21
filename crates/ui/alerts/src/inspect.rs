/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:46:38.654596
+ Revised: 	2026/12/21 01:46:38.654596
*/

//! What the tab says of itself to the UI tests.

use crate::{
    AlertsTab,
    draw::{icon_of, role_of},
};
use bounty_board_alerts::{
    NotificationRecord,
    log_view::{delivery_chip, delivery_hint, look_of},
};
use bounty_board_core::words::words;
use bounty_board_i18n::t;
use bounty_board_ui_shared::driver::Inspect;
use gpui::{App, Window};
use serde_json::{Value, json};

impl AlertsTab {
    /// What an entry shows: its words, its mark and colour, its chips, and its text and link while open.
    fn told(&self, record: &NotificationRecord) -> Value {
        let look = look_of(&record.kind);
        let chips: Vec<String> = record
            .deliveries
            .iter()
            .map(|d| delivery_chip(d, &self.names))
            .collect();
        let hints: Vec<String> = record.deliveries.iter().map(delivery_hint).collect();
        let open = self.open.is_open(record.id);
        json!({
            "id": record.id,
            "title": record.title,
            "read": record.read,
            "icon": format!("{:?}", icon_of(look.mark)),
            "role": look.tone.map(|tone| format!("{:?}", role_of(tone))),
            "chips": chips,
            "hints": hints,
            "age": words().relative_time(record.created_at, self.services.clock.now()),
            "open": open,
            "body": open.then(|| record.body.clone()),
            "link": (open && !record.link.is_empty()).then(|| t("alerts.open_link")),
        })
    }
}

impl Inspect for AlertsTab {
    fn inspect(&self, _: &Window, _: &App) -> Value {
        let entries: Vec<Value> = self
            .records
            .iter()
            .map(|record| self.told(record))
            .collect();
        json!({
            "loaded": self.loader.loaded(),
            "entries": entries,
            "nothing": (self.loader.loaded() && self.records.is_empty()).then(|| t("alerts.empty")),
            "mark_read": self.can_mark_read(),
            "send_test": !self.testing,
        })
    }
}
