/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:33.926664
+ Revised: 	2026/12/21 03:12:52.935030
*/

//! The tab in a window of gpui's own making, read and changed through its own methods, and what it says.

use super::made_up::World;
use crate::StoresTab;
use bounty_board_settings::{SettingsRepository, view_state::StoreFilters};
use bounty_board_ui_shared::{
    driver::Inspect,
    fields::InputEvent,
    messages::{Kind, messages},
    tab::Tab,
};
use gpui::{Entity, TestAppContext, VisualTestContext};
use serde_json::Value;
use std::time::{Duration, Instant};

pub struct Shown<'a> {
    pub tab: Entity<StoresTab>,
    pub cx: &'a mut VisualTestContext,
}

impl<'a> Shown<'a> {
    /// The tab on `world` in a window, in English, once it has read everything.
    pub fn new(world: &World, cx: &'a mut TestAppContext) -> Self {
        let mut shown = Self::unread(world, cx);
        shown.refresh();
        shown
    }

    /// The tab on `world`, made but not read yet.
    pub fn unread(world: &World, cx: &'a mut TestAppContext) -> Self {
        bounty_board_i18n::choose("en");
        let services = world.services();
        let (tab, cx) = cx.add_window_view(|window, cx| StoresTab::new(services, window, cx));
        Self { tab, cx }
    }

    /// Reads again, as when the tab is shown, and waits until it shows what it read.
    pub fn refresh(&mut self) {
        self.tab.update(self.cx, |tab, cx| tab.refresh(cx));
        self.settle();
    }

    /// Waits until nothing is read any more.
    pub fn settle(&mut self) {
        self.wait_until("the reads ended", |shown| !shown.busy());
    }

    /// Waits until the tab is `reached`, failing after 20 s with what it shows.
    pub fn wait_until(&mut self, what: &str, reached: impl Fn(&mut Self) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            self.cx.run_until_parked();
            if reached(self) {
                return;
            }
            assert!(Instant::now() < deadline, "never {what}: {}", self.told());
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn busy(&mut self) -> bool {
        let loading = self.tab.read_with(self.cx, |tab, _| tab.loader.busy());
        let cards = self.told()["cards"].take();
        let cards = cards.as_object().cloned().unwrap_or_default();
        loading
            || cards
                .values()
                .any(|card| card["details"]["reading"] == true)
    }

    pub fn told(&mut self) -> Value {
        let tab = self.tab.clone();
        self.cx
            .update(|window, cx| tab.read(cx).inspect(window, cx))
    }

    /// The IDs of the cards shown, in their order.
    pub fn listed(&mut self) -> Vec<i64> {
        let rows = self.told()["rows"].take();
        let rows: Vec<String> = serde_json::from_value(rows).expect("the rows");
        let cards = rows.iter().filter_map(|row| row.strip_prefix("card "));
        cards.map(|id| id.parse().expect("an ID")).collect()
    }

    /// Every word the tab shows that a test looks for: rows, count, nothing, the store's page and each card's.
    pub fn texts(&mut self) -> String {
        self.told().to_string()
    }

    pub fn change(&mut self, change: impl FnOnce(&mut StoresTab, &mut gpui::Context<StoresTab>)) {
        self.tab.update(self.cx, change);
        self.settle();
    }

    pub fn search(&mut self, text: &str) {
        let field = self.tab.read_with(self.cx, |tab, _| tab.search.clone());
        field.update(self.cx, |field, cx| {
            field.set_text(text, cx);
            cx.emit(InputEvent::Changed);
            cx.emit(InputEvent::Left);
        });
        self.settle();
    }

    pub fn open_store(&mut self, store_id: Option<i64>) {
        self.change(|tab, cx| tab.open_store(store_id, cx));
    }

    pub fn saved(&mut self, world: &World) -> StoreFilters {
        self.cx.run_until_parked();
        world.settings.current().view.stores.clone()
    }

    /// The messages on screen: whether each is an error, and its words.
    pub fn messages(&mut self) -> Vec<(bool, String)> {
        self.cx.update(|_, cx| {
            let shown = messages(cx);
            let texts = shown.read(cx).texts();
            let told = texts
                .into_iter()
                .map(|(kind, text)| (kind == Kind::Failure, text.to_owned()));
            told.collect()
        })
    }
}
