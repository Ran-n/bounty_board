/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:46:39.122840
+ Revised: 	2026/12/21 01:46:39.122840
*/

//! The tab in a window of gpui's own, on the fakes, and what the tests ask of it.

use super::made_up::World;
use crate::AlertsTab;
use bounty_board_ui_shared::{
    driver::Inspect,
    messages::messages,
    tab::{Request, Tab},
};
use gpui::{Entity, TestAppContext, VisualTestContext};
use serde_json::Value;
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

/// What the tab asked of the window, in order.
pub type Asked = Rc<RefCell<Vec<Request>>>;

/// The tab on `world` in a window, its log read, in English; and what it asks of the window.
pub fn tab<'a>(
    world: &World,
    cx: &'a mut TestAppContext,
) -> (Entity<AlertsTab>, Asked, &'a mut VisualTestContext) {
    bounty_board_i18n::choose("en");
    let services = world.services();
    let (tab, cx) = cx.add_window_view(|window, cx| AlertsTab::new(services, window, cx));
    let asked: Asked = Rc::default();
    let heard = Rc::clone(&asked);
    cx.update(|_, cx| {
        cx.subscribe(&tab, move |_, request: &Request, _| {
            heard.borrow_mut().push(request.clone())
        })
        .detach();
    });
    tab.update(cx, |tab, cx| tab.refresh(cx));
    settle(&tab, cx);
    (tab, asked, cx)
}

/// Waits until nothing the tab started is under way.
pub fn settle(tab: &Entity<AlertsTab>, cx: &mut VisualTestContext) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        cx.run_until_parked();
        let busy = tab.read_with(cx, |tab, _| tab.loader.busy() || tab.marking || tab.testing);
        if !busy {
            return;
        }
        assert!(Instant::now() < deadline, "the tab never finished its work");
        std::thread::sleep(Duration::from_millis(2));
    }
}

pub fn told(tab: &Entity<AlertsTab>, cx: &mut VisualTestContext) -> Value {
    cx.update(|window, cx| tab.read(cx).inspect(window, cx))
}

pub fn entry(tab: &Entity<AlertsTab>, at: usize, cx: &mut VisualTestContext) -> Value {
    told(tab, cx)["entries"][at].take()
}

pub fn toggle(tab: &Entity<AlertsTab>, id: i64, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| tab.toggle(id, cx));
    cx.run_until_parked();
}

/// The messages on screen, the newest last.
pub fn shown(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| {
        let messages = messages(cx).read(cx);
        messages
            .texts()
            .into_iter()
            .map(|(_, text)| text.to_owned())
            .collect()
    })
}

pub fn send_test(tab: &Entity<AlertsTab>, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| tab.send_test(cx));
    settle(tab, cx);
}

pub fn mark_all_read(tab: &Entity<AlertsTab>, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| tab.mark_all_read(cx));
    settle(tab, cx);
}
