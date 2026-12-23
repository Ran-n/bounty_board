/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:59:15.886273
+ Revised: 	2026/12/20 15:59:15.886273
*/

//! The tab in a window of gpui's own making, for what needs no drawing to be told.

use super::made_up::{World, quits};
use crate::{SettingsTab, UpdateActions};
use bounty_board_ui_shared::{
    driver::Inspect,
    fields::{InputEvent, SavingField},
    messages::{Kind, messages},
    tab::{Request, Tab},
};
use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use serde_json::Value;
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

pub struct Shown<'a> {
    pub world: World,
    pub tab: Entity<SettingsTab>,
    pub updates: Entity<UpdateActions>,
    /// What the tab asked of the window.
    pub asked: Rc<RefCell<Vec<Request>>>,
    pub cx: &'a mut VisualTestContext,
}

/// The tab just opened, with everything read.
pub fn show(world: World, cx: &mut TestAppContext) -> Shown<'_> {
    let mut shown = open(world, cx);
    shown.read();
    shown
}

/// The tab just opened.
pub fn open(world: World, cx: &mut TestAppContext) -> Shown<'_> {
    bounty_board_i18n::choose("en");
    let quit = quits(&world);
    let (checker, installs) = (world.updates.clone(), world.installs.clone());
    let updates = cx.update(|cx| cx.new(|cx| UpdateActions::new(checker, installs, quit, cx)));
    let (services, actions) = (world.services(), updates.clone());
    let (tab, cx) =
        cx.add_window_view(|window, cx| SettingsTab::new(services, actions, window, cx));
    let asked = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&asked);
    cx.update(|_, cx| {
        let hear = move |_: Entity<SettingsTab>, request: &Request, _: &mut gpui::App| {
            heard.borrow_mut().push(request.clone());
        };
        cx.subscribe(&tab, hear).detach();
        tab.update(cx, |tab, cx| tab.refresh(cx));
    });
    cx.run_until_parked();
    Shown {
        world,
        tab,
        updates,
        asked,
        cx,
    }
}

/// Every secret was read, or couldn't be.
fn secrets_read(told: &Value) -> bool {
    let secrets = told["channels"]["secrets"].as_array();
    let mut secrets = secrets.expect("the secrets").iter();
    secrets.all(|secret| secret["read"] == true)
}

impl Shown<'_> {
    /// What the tab says of itself.
    pub fn told(&mut self) -> Value {
        let tab = self.tab.clone();
        self.cx
            .update(|window, cx| tab.read(cx).inspect(window, cx))
    }

    /// Until the tab says so: the work is done on threads gpui's test application doesn't wait for.
    pub fn until(&mut self, what: &str, reached: impl Fn(&Value) -> bool) -> Value {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            self.cx.run_until_parked();
            let told = self.told();
            if reached(&told) {
                return told;
            }
            assert!(Instant::now() < deadline, "never {what}: {told:#}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Until the secrets and the browsers are read.
    pub fn read(&mut self) -> Value {
        self.until("read", |told| {
            told["system"]["read"] == true && secrets_read(told)
        })
    }

    /// Open the tab again, as after a look at another.
    pub fn again(&mut self) {
        self.tab.update(self.cx, |tab, cx| tab.refresh(cx));
        self.cx.run_until_parked();
    }

    /// The last message shown, once there is one.
    pub fn message(&mut self) -> (Kind, String) {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(last) = self.messages().pop() {
                return last;
            }
            assert!(Instant::now() < deadline, "no message came");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// The last message shown, which is of a failure.
    pub fn failure(&mut self) -> String {
        let (kind, said) = self.message();
        assert_eq!(kind, Kind::Failure, "{said}");
        said
    }

    pub fn messages(&mut self) -> Vec<(Kind, String)> {
        self.cx.run_until_parked();
        self.cx.update(|_, cx| {
            let messages = messages(cx);
            let texts = messages.read(cx).texts().into_iter();
            texts.map(|(kind, text)| (kind, text.to_owned())).collect()
        })
    }

    /// Type `text` in a field and leave it.
    pub fn type_in(&mut self, field: &Entity<SavingField>, text: &str) {
        self.cx.update(|_, cx| {
            let input = field.read(cx).input().clone();
            input.update(cx, |input, cx| {
                input.set_text(text, cx);
                cx.emit(InputEvent::Left);
            });
        });
        self.cx.run_until_parked();
    }

    pub fn error_of(&mut self, field: &Entity<SavingField>) -> Option<String> {
        self.cx.update(|_, cx| field.read(cx).error())
    }

    pub fn text_of(&mut self, field: &Entity<SavingField>) -> String {
        self.cx
            .update(|_, cx| field.read(cx).input().read(cx).text().to_owned())
    }

    /// Before another window opens: there is one in the app.
    pub fn close(self) -> World {
        self.cx.update(|window, _| window.remove_window());
        self.cx.run_until_parked();
        self.world
    }
}

/// Do something to a section of the tab.
macro_rules! act {
    ($shown:expr, $section:ident, |$on:ident, $cx:ident| $act:expr) => {{
        let section = $shown
            .tab
            .read_with($shown.cx, |tab, _| tab.$section.clone());
        let done = section.update($shown.cx, |$on, $cx| $act);
        $shown.cx.run_until_parked();
        done
    }};
}
pub(crate) use act;
