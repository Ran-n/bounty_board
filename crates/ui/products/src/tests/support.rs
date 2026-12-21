/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:32:15.537320
+ Revised: 	2026/12/20 16:31:49.222267
*/

//! The tab in gpui's own test application: shown, asked and waited for.

use super::made_up::World;
use crate::ProductsTab;
use bounty_board_ui_shared::{
    driver::Inspect,
    tab::{Tab, Taken},
};
use gpui::{Entity, Keystroke, TestAppContext, VisualTestContext};
use serde_json::Value;
use std::time::{Duration, Instant};

pub type Shown = Entity<ProductsTab>;
pub type Titled = (String, Vec<String>);

/// The tab on `world` in a window, its products read, in English.
pub fn tab<'a>(world: &World, cx: &'a mut TestAppContext) -> (Shown, &'a mut VisualTestContext) {
    bounty_board_i18n::choose("en");
    let services = world.services();
    let (tab, cx) = cx.add_window_view(|window, cx| ProductsTab::new(services, window, cx));
    read(&tab, cx);
    (tab, cx)
}

/// Waits until `reached`: the work of other threads is not gpui's test application's to wait for.
pub fn wait(
    what: &str,
    cx: &mut VisualTestContext,
    reached: impl Fn(&mut VisualTestContext) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        cx.run_until_parked();
        if reached(cx) {
            return;
        }
        assert!(Instant::now() < deadline, "{what} never came");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Waits until what was asked for is shown, or why not.
pub fn settle(tab: &Shown, cx: &mut VisualTestContext) {
    wait("the products", cx, |cx| {
        !tab.read_with(cx, |tab, _| tab.loader.busy())
    });
}

pub fn read(tab: &Shown, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| tab.refresh(cx));
    settle(tab, cx);
}

pub fn told(tab: &Shown, cx: &mut VisualTestContext) -> Value {
    cx.update(|window, cx| tab.read(cx).inspect(window, cx))
}

pub fn groups(tab: &Shown, cx: &mut VisualTestContext) -> Vec<Titled> {
    let groups = told(tab, cx)["groups"].take();
    serde_json::from_value(groups).expect("titles, each with its tiles'")
}

/// The titles of the products shown, in their order.
pub fn titles(tab: &Shown, cx: &mut VisualTestContext) -> Vec<String> {
    let groups = groups(tab, cx).into_iter();
    groups.flat_map(|(_, titles)| titles).collect()
}

/// What the open product's page says.
pub fn page(tab: &Shown, cx: &mut VisualTestContext) -> Value {
    told(tab, cx)["page"].take()
}

/// A product's page, as a click on its tile opens it.
pub fn open(tab: &Shown, id: i64, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| tab.open_product(Some(id), cx));
    settle(tab, cx);
}

/// Back to the list, as the arrow of the page goes.
pub fn back(tab: &Shown, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| tab.open_product(None, cx));
    settle(tab, cx);
}

/// Waits until the open product's page was read, or could not be.
pub fn page_read(tab: &Shown, cx: &mut VisualTestContext) {
    wait("the product's page", cx, |cx| {
        let page = page(tab, cx);
        !(page["details"].is_null() && page["problem"].is_null())
    });
}

/// Where the picture shown big is: which of how many.
pub fn at(tab: &Shown, cx: &mut VisualTestContext) -> (u64, usize) {
    let page = page(tab, cx);
    let pictures = page["pictures"].as_array().expect("the pictures").len();
    (page["at"].as_u64().expect("a place"), pictures)
}

/// What the counter of the pictures says; nothing without one.
pub fn counter(tab: &Shown, cx: &mut VisualTestContext) -> Option<String> {
    serde_json::from_value(page(tab, cx)["counter"].take()).expect("words, or none")
}

pub fn key(tab: &Shown, keys: &str, cx: &mut VisualTestContext) -> Taken {
    let key = Keystroke::parse(keys).expect("a key");
    let taken = tab.update(cx, |tab, cx| tab.on_key(&key, cx));
    cx.run_until_parked();
    taken
}
