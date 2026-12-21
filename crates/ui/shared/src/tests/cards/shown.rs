/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:35.602441
+ Revised: 	2026/12/20 15:29:35.602441
*/

//! The cards on a window of gpui's own making, clicked and typed in by the names of their parts.

use super::{
    made_up::{PLACE, World},
    tab::StoreCards,
};
use crate::{
    begin_frame,
    driver::registry,
    messages::Kind,
    native::MadeUpPlace,
    tests::{told, until},
};
use gpui::{
    AppContext, Context, Entity, IntoElement, Modifiers, Render, TestAppContext, VisualTestContext,
    Window, px, size,
};
use serde_json::Value;
use std::{
    io,
    rc::Rc,
    sync::{Arc, Mutex},
};

/// What this thread and the threads it starts log, read while it is written: the end of work whose window is gone is
/// seen nowhere else.
#[derive(Clone, Default)]
pub struct Log(Arc<Mutex<Vec<u8>>>);

impl io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().expect("the log").write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Log {
    /// Listens until what is returned is dropped.
    pub fn listen(&self) -> tracing::subscriber::DefaultGuard {
        // it also sees to it that no other test's thread keeps this one from hearing (see there)
        bounty_board_core::log_capture::logs(|| ());
        let log = self.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(move || log.clone())
            .with_ansi(false)
            .finish();
        tracing::subscriber::set_default(subscriber)
    }

    /// Runs what waits on the UI thread until `text` is logged.
    pub fn wait_for(&self, text: &str, cx: &mut TestAppContext) {
        until(cx, text, |_| {
            let log = self.0.lock().expect("the log");
            String::from_utf8_lossy(&log).contains(text)
        });
    }
}

/// What a window draws a page in, so where its parts were drawn is known.
struct Alone<V>(Entity<V>);

impl<V: Render> Render for Alone<V> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        begin_frame(window, cx);
        self.0.clone()
    }
}

/// A page in a window of its own, tall enough to show it whole.
pub fn alone<V: Render>(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
) -> (Entity<V>, &mut VisualTestContext) {
    bounty_board_i18n::choose("en");
    let (root, cx) = cx.add_window_view(|window, cx| Alone(cx.new(|cx| build(window, cx))));
    cx.simulate_resize(size(px(1180.0), px(3000.0)));
    cx.run_until_parked();
    (root.read_with(cx, |root, _| root.0.clone()), cx)
}

/// Whether a part called `name` is drawn.
pub fn has_part(name: &str, cx: &mut VisualTestContext) -> bool {
    cx.run_until_parked();
    cx.update(|_, cx| registry::place_of(name, cx)).is_some()
}

/// Clicks the part called `name`, without waiting for what it starts.
pub fn press_part(name: &str, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    let place = cx.update(|_, cx| registry::place_of(name, cx));
    let place = place.unwrap_or_else(|| panic!("no {name} is drawn"));
    cx.simulate_click(place.center(), Modifiers::none());
    cx.run_until_parked();
}

pub struct Shown<'a> {
    pub world: Rc<World>,
    pub tab: Entity<StoreCards>,
    pub cx: &'a mut VisualTestContext,
}

impl<'a> Shown<'a> {
    /// The cards of `world`, in English, once everything they read is here.
    pub fn new(world: World, cx: &'a mut TestAppContext) -> Self {
        let mut shown = Self::at_once(world, cx);
        shown.settle();
        shown
    }

    /// As [`Self::new`], not waiting for what is read.
    pub fn at_once(world: World, cx: &'a mut TestAppContext) -> Self {
        cx.update(|cx| cx.set_global(MadeUpPlace(Some(PLACE))));
        let world = Rc::new(world);
        let (tab, cx) = alone(cx, |window, cx| StoreCards::new(&world, window, cx));
        Self { world, tab, cx }
    }

    /// Waits for every request and read under way.
    pub fn settle(&mut self) {
        let tab = self.tab.clone();
        let idle = move |cx: &mut TestAppContext| cx.read(|cx| !tab.read(cx).is_working(cx));
        until(self.cx, "the answer", idle);
    }

    /// Whether a part called `name` is drawn.
    pub fn has(&mut self, name: &str) -> bool {
        has_part(name, self.cx)
    }

    /// Clicks the part called `name`, without waiting for what it starts.
    pub fn press(&mut self, name: &str) {
        press_part(name, self.cx);
    }

    /// Clicks the part called `name` and waits for what it starts.
    pub fn click(&mut self, name: &str) {
        self.press(name);
        self.settle();
    }

    /// Puts `text` in the answer field, in place of what it holds.
    pub fn type_answer(&mut self, text: &str) {
        self.cx.simulate_keystrokes("ctrl-a backspace");
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    pub fn press_key(&mut self, key: &str) {
        self.cx.simulate_keystrokes(key);
        self.cx.run_until_parked();
    }

    /// Reads the tab's data again, as after a check.
    pub fn refresh(&mut self) {
        self.refresh_at_once();
        self.settle();
    }

    /// As [`Self::refresh`], not waiting for what is read.
    pub fn refresh_at_once(&mut self) {
        self.tab.update(self.cx, |tab, cx| tab.refresh(cx));
        self.cx.run_until_parked();
    }

    /// The event's entry row.
    pub fn entry(&mut self, event_id: i64) -> Value {
        self.cx.run_until_parked();
        self.tab
            .read_with(self.cx, |tab, cx| tab.entry(event_id, cx))
    }

    /// The chip of `player` in the event's row; `None` when there is none.
    pub fn chip_of(&mut self, event_id: i64, player: i64) -> Option<Value> {
        let name = format!("entry-{event_id}-{player}");
        let entry = self.entry(event_id);
        let mut chips = entry["chips"].as_array()?.iter();
        chips.find(|chip| chip["name"] == *name).cloned()
    }

    pub fn chip(&mut self, event_id: i64, player: i64) -> Value {
        let chip = self.chip_of(event_id, player);
        chip.unwrap_or_else(|| panic!("no chip of player {player}: {}", self.entry(event_id)))
    }

    /// What the player's chip shows: `enter`, `entered`, `arm` or `armed`.
    pub fn look(&mut self, event_id: i64, player: i64) -> String {
        let chip = self.chip(event_id, player);
        chip["look"].as_str().expect("a look").to_owned()
    }

    /// The event's badges and open details.
    pub fn details(&mut self, event_id: i64) -> Value {
        self.cx.run_until_parked();
        self.tab
            .read_with(self.cx, |tab, cx| tab.detail(event_id, cx))
    }

    /// The messages on screen.
    pub fn told(&mut self) -> Vec<(Kind, String)> {
        told(self.cx)
    }

    /// The newest message.
    pub fn message(&mut self) -> String {
        let (_, text) = self.told().pop().expect("a message");
        text
    }

    /// The window closes, with everything on it.
    pub fn close(self) -> &'a mut VisualTestContext {
        let Self { tab, cx, .. } = self;
        drop(tab);
        cx.update(|window, _| window.remove_window());
        cx.run_until_parked();
        cx
    }
}
