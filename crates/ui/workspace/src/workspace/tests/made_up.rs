/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:12:48.279026
+ Revised: 	2026/12/22 18:31:05.059011
*/

//! What a window under test is made of: the made-up model and tabs, settings in memory, and doors that write down who
//! knocked.

mod model;
mod tabs;

pub use model::{FakeData, Licensed, checked, went_well};
pub use tabs::MadeUp;

use crate::{
    Acted, LockDoors, MakeLock, MakeParts, MapDoor, Offer, Parts, Progress, Services, UpdateNotice,
    lock_with,
};
use bounty_board_core::testing::FakePictureReader;
use bounty_board_settings::{
    Browsers, Settings, SettingsRepository,
    testing::{FakeBrowserCatalog, FakeSettings},
};
use bounty_board_ui_shared::{
    Located,
    driver::Inspect,
    tab::{MapTarget, TabId},
};
use gpui::{
    App, AppContext, Context, FocusHandle, Focusable, InteractiveElement, IntoElement,
    ParentElement, Render, Styled, Window, div,
};
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc, sync::Arc};
use tabs::{Diary, Seen, made_up};

/// The settings, in memory.
pub struct Remembered(pub Arc<FakeSettings>);

impl Remembered {
    pub fn now(&self) -> Arc<Settings> {
        self.0.current()
    }

    pub fn change(&self, mut change: impl FnMut(&mut Settings)) {
        let changed = self.0.update(&mut change);
        changed.expect("the settings take a change");
    }
}

/// What the window asked of the Map tab and of the update notice, and what the notice offers.
#[derive(Default)]
pub struct Doors {
    pub asked: RefCell<Vec<String>>,
    pub offer: RefCell<Option<Offer>>,
    pub installs: RefCell<bool>,
}

impl MapDoor for Doors {
    fn focus(&self, target: &MapTarget, _: &mut App) {
        self.asked.borrow_mut().push(format!("focus {target:?}"));
    }

    fn pick_home(&self, _: &mut App) {
        self.asked.borrow_mut().push("pick home".to_owned());
    }
}

impl UpdateNotice for Doors {
    fn offer(&self, _: &App) -> Option<Offer> {
        self.offer.borrow().clone()
    }

    fn act(&self, _: &mut App) -> Acted {
        self.asked.borrow_mut().push("act".to_owned());
        if *self.installs.borrow() {
            Acted::Yes
        } else {
            Acted::No
        }
    }

    fn cancel(&self, _: &mut App) {
        self.asked.borrow_mut().push("cancel".to_owned());
    }

    fn reveal(&self, _: &mut App) {
        self.asked.borrow_mut().push("reveal updates".to_owned());
    }
}

pub fn version_out(progress: Progress) -> Offer {
    let label = match progress {
        Progress::Waiting => {
            bounty_board_i18n::t_with("shell.update_install", &[("version", &"1.2.0")])
        }
        Progress::Downloading => {
            bounty_board_i18n::t_with("shell.update_downloading", &[("percent", &42)])
        }
        Progress::UnderWay => bounty_board_i18n::t("shell.update_restart"),
    };
    Offer {
        label: label.into(),
        progress,
    }
}

/// Everything a window is made of, and what it did with it.
pub struct World {
    pub settings: Remembered,
    pub data: Arc<FakeData>,
    pub doors: Rc<Doors>,
    pub browsers: Arc<FakeBrowserCatalog>,
    diaries: Rc<Vec<(TabId, Diary)>>,
    /// What the Settings reachable from the licence screen did.
    pub locked_settings: Diary,
}

impl World {
    pub fn new(settings: Settings, data: Arc<FakeData>) -> Self {
        let diaries = TabId::ALL.map(|id| (id, Diary::default()));
        Self {
            settings: Remembered(Arc::new(FakeSettings::new(settings))),
            data,
            doors: Rc::default(),
            browsers: Arc::default(),
            diaries: Rc::new(diaries.into()),
            locked_settings: Diary::default(),
        }
    }

    /// The licence screen with the notice of a new version and a Settings of its own above it, as the app's is.
    pub fn make_lock(&self) -> MakeLock {
        let (doors, diary) = (Rc::clone(&self.doors), Rc::clone(&self.locked_settings));
        let settings = Arc::clone(&self.settings.0);
        Rc::new(move |window, cx| {
            let screen = cx.new(|cx| LockCard(cx.focus_handle()));
            let settings = made_up((TabId::Settings, &diary), &settings, window, cx);
            let notice: Rc<dyn UpdateNotice> = doors.clone();
            lock_with(screen, LockDoors { notice, settings })
        })
    }

    pub fn services(&self) -> Services {
        let settings: Arc<dyn SettingsRepository> = self.settings.0.clone();
        Services {
            data: self.data.clone(),
            browsers: Arc::new(Browsers::new(self.browsers.clone(), Arc::clone(&settings))),
            settings,
            pictures: Arc::new(FakePictureReader::default()),
        }
    }

    pub fn make_parts(&self) -> MakeParts {
        let (diaries, doors) = (Rc::clone(&self.diaries), Rc::clone(&self.doors));
        let settings = Arc::clone(&self.settings.0);
        Rc::new(move |window, cx| {
            let tabs = diaries.iter();
            let tabs = tabs.map(|(id, seen)| made_up((*id, seen), &settings, window, cx));
            Parts {
                tabs: tabs.collect(),
                map: doors.clone(),
                updates: doors.clone(),
            }
        })
    }

    pub fn seen(&self, tab: TabId) -> std::cell::Ref<'_, Seen> {
        let diary = self.diaries.iter().find(|(id, _)| *id == tab);
        diary.expect("a made-up tab").1.borrow()
    }

    pub fn asked(&self) -> Vec<String> {
        self.doors.asked.borrow().clone()
    }
}

/// The licence screen: a card that says so, and takes the keyboard as its key field does.
pub struct LockCard(FocusHandle);

impl Focusable for LockCard {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.0.clone()
    }
}

impl Render for LockCard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let card = div()
            .track_focus(&self.0)
            .child("Enter your licence key")
            .located("licence-card");
        bounty_board_ui_shared::style::column()
            .size_full()
            .items_center()
            .justify_center()
            .child(card)
    }
}

impl Inspect for LockCard {
    fn inspect(&self, window: &Window, _: &App) -> Value {
        json!({ "screen": "licence screen", "focused": self.0.is_focused(window) })
    }
}
