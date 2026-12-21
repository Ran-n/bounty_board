/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:48:08.504242
+ Revised: 	2026/12/21 00:28:46.402322
*/

//! What the tab says of itself to the UI tests.

use crate::{EventsTab, draw::group_title};
use bounty_board_check::{CardRow, event_badges};
use bounty_board_core::{tracking::TrackedPage, words::words};
use bounty_board_i18n::t;
use bounty_board_ui_shared::driver::Inspect;
use gpui::{App, Window};
use serde_json::{Value, json};

impl EventsTab {
    /// The titles in their order, each followed by its cards'.
    fn told_groups(&self) -> Vec<(String, Vec<&str>)> {
        let mut groups: Vec<(String, Vec<&str>)> = Vec::new();
        for row in self.rows.iter() {
            match row {
                CardRow::Title(group, count) => {
                    groups.push((group_title(group.key(), *count), Vec::new()));
                }
                CardRow::Cards(pages) => {
                    if let Some((_, titles)) = groups.last_mut() {
                        titles.extend(pages.iter().map(|page| page.page.title.as_str()));
                    }
                }
            }
        }
        groups
    }

    /// What the badges of `page`'s card say.
    fn told_badges(&self, page: &TrackedPage) -> Vec<String> {
        let badges = event_badges(page, self.services.clock.now());
        badges.iter().map(|badge| badge.words(&words()).0).collect()
    }
}

impl Inspect for EventsTab {
    fn inspect(&self, window: &Window, cx: &App) -> Value {
        let cards = self.pages.iter();
        let badges = cards.map(|page| (page.page.title.clone(), self.told_badges(page).into()));
        let levels = self.list.levels.options().iter();
        let levels: Vec<String> = levels
            .map(|level| t(&format!("events.level_{level}")))
            .collect();
        json!({
            "loaded": self.loader.loaded(),
            "groups": self.told_groups(),
            "badges": badges.collect::<serde_json::Map<String, Value>>(),
            "nothing": self.rows.is_empty().then(|| self.nothing_shown()),
            "query": self.search.read(cx).text(),
            "searching": self.search.read(cx).is_focused(window),
            "levels": levels,
            "picked": self.list.levels.saved(),
            "order": self.list.order.current(),
            "removed": self.list.show_removed,
            "columns": self.columns,
        })
    }
}
