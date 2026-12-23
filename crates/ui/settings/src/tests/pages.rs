/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:58.595987
+ Revised: 	2026/12/22 16:22:55.073849
*/

//! The tab served on a real, cloaked window, where the app's own window has it: beside the rail and under the header.
//! A key brings a part of the page to the top: how far the wheel goes is the user's own setting in Windows.

mod found;

use super::made_up::{World, quits};
use crate::{SettingsTab, UpdateActions};
use async_channel::Sender;
use bounty_board_settings::{
    FolderOpener, SettingsRepository,
    format::to_value,
    testing::{FakeFolders, FakeSettings},
};
use bounty_board_ui_shared::{
    driver::{Inspect, serve},
    tab::{Request, Tab},
};
pub use found::Found;
use gpui::{
    App, AppContext, Context, Entity, IntoElement, KeystrokeEvent, ParentElement, Render, Styled,
    Window, div, px,
};
use serde_json::{Value, json};
use std::{io, path::Path, sync::Arc};

#[test]
#[ignore = "the window the tests of `rendered` start"]
fn the_page() {
    serve("tests::pages::the_page", |window, cx| {
        let found = Found::asked_for();
        let world = found.world();
        let (checker, installs) = (world.updates.clone(), world.installs.clone());
        let quit = quits(&world);
        let updates = cx.new(|cx| UpdateActions::new(checker, installs, quit, cx));
        let mut services = world.services();
        services.opener = Arc::new(Opens {
            opener: Arc::clone(&world.opener),
            tell: draw_when_told(&world.settings, cx),
        });
        let tab = cx.new(|cx| {
            if found == Found::OnLicenceScreen {
                SettingsTab::for_licence_screen(services, updates, window, cx)
            } else {
                SettingsTab::new(services, updates, window, cx)
            }
        });
        tab.update(cx, |tab, cx| tab.refresh(cx));
        cx.observe_keystrokes(Page::bring).detach();
        cx.subscribe(&tab, |page: &mut Page, _, asked: &Request, cx| {
            page.asked.push(format!("{asked:?}"));
            cx.notify();
        })
        .detach();
        Page {
            tab,
            world,
            asked: Vec::new(),
        }
    });
}

/// The file manager, which has the page drawn anew once it opened a folder.
struct Opens {
    opener: Arc<FakeFolders>,
    tell: Sender<()>,
}

impl FolderOpener for Opens {
    fn open(&self, folder: &Path) -> io::Result<()> {
        self.opener.open(folder)?;
        self.tell.try_send(()).expect("the page hears");
        Ok(())
    }
}

/// A state is of the last frame drawn: what was saved, or told, is in one of its own.
fn draw_when_told(settings: &Arc<FakeSettings>, cx: &mut Context<Page>) -> Sender<()> {
    let (tell, saved) = async_channel::unbounded();
    let saves = tell.clone();
    settings.subscribe(Box::new(move |_| {
        saves.try_send(()).expect("the page hears");
    }));
    cx.spawn(
        async move |page, cx| {
            while saved.recv().await.is_ok() && page.update(cx, |_, cx| cx.notify()).is_ok() {}
        },
    )
    .detach();
    tell
}

/// The tab with the rail's and the header's room left free.
struct Page {
    tab: Entity<SettingsTab>,
    world: World,
    /// What the tab asked of the window.
    asked: Vec<String>,
}

impl Page {
    /// A key is the tab's first, as in the app's window. Ctrl and a digit bring that part to the top, Ctrl and U the
    /// updates as the header does.
    fn bring(&mut self, pressed: &KeystrokeEvent, _: &mut Window, cx: &mut Context<Self>) {
        let key = &pressed.keystroke;
        self.tab.update(cx, |tab, cx| {
            if !key.modifiers.control {
                tab.on_key(key, cx);
            } else if key.key == "u" {
                tab.reveal_updates(cx);
            } else if let Ok(part) = key.key.parse() {
                tab.scroll.scroll_to_top_of_item(part);
                cx.notify();
            }
        });
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .pt(px(62.0))
            .pl(px(109.0))
            .pr(px(16.0))
            .pb(px(16.0))
            .child(self.tab.clone())
    }
}

impl Inspect for Page {
    fn inspect(&self, window: &Window, cx: &App) -> Value {
        let mut told = self.tab.read(cx).inspect(window, cx);
        let opened = self.world.opener.opened().into_iter();
        let opened: Vec<String> = opened.map(|path| path.display().to_string()).collect();
        told["saved"] = to_value(&self.world.current());
        told["asked"] = json!(self.asked);
        told["opened"] = json!(opened);
        told["order"] = json!(self.world.installer.order());
        told
    }
}
