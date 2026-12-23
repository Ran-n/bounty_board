/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:12:47.997220
+ Revised: 	2026/12/22 16:02:37.276722
*/

//! The window's frame on made-up tabs and a made-up model: most of it in gpui's own test application, where a test can
//! ask the entities; what is drawn, clicked and typed on a real window, which `pages` serves and `rendered` tests.

mod header;
mod leaving;
mod licence;
mod locked;
#[cfg(windows)]
mod locked_rendered;
mod made_up;
mod navigation;
#[cfg(windows)]
mod pages;
#[cfg(windows)]
mod rendered;
mod themes;
mod typing;

use crate::{Setup, Tray, Workspace};
use bounty_board_settings::{Border, Settings};
use bounty_board_ui_shared::{
    messages::{Kind, messages},
    theme::Brightness,
};
use gpui::{Entity, TestAppContext, VisualTestContext};
use made_up::{FakeData, World};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// A window on `world`, its first reads done, in English.
fn window<'a>(
    world: &World,
    tray: Tray,
    cx: &'a mut TestAppContext,
) -> (Entity<Workspace>, &'a mut VisualTestContext) {
    bounty_board_i18n::choose("en");
    let setup = setup(world, tray);
    let placement = world.settings.now().view.window.clone();
    let (workspace, cx) =
        cx.add_window_view(|window, cx| Workspace::new(setup, placement, window, cx));
    workspace.update(cx, |workspace, _| {
        workspace.asks.is_minimized = |_| false;
        workspace.asks.border = |_| Border::default();
    });
    if world.data.is_licensed() {
        read(&workspace, cx);
    }
    (workspace, cx)
}

fn setup(world: &World, tray: Tray) -> Setup {
    Setup {
        services: world.services(),
        on_open: crate::empty::on_open(),
        make_parts: world.make_parts(),
        make_lock: crate::empty::make_lock(),
        tray,
        appearance: Some(Brightness::Dark),
        runner: bounty_board_ui_shared::Runner::TestDriver,
    }
}

/// Waits until the header's log was read as often as it was asked for: reads are on threads of their own, which gpui's
/// test application doesn't wait for.
fn read(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        cx.run_until_parked();
        let done = workspace.read_with(cx, |workspace, _| {
            workspace.log_loader.loaded() && !workspace.log_loader.busy()
        });
        if done {
            return;
        }
        assert!(Instant::now() < deadline, "the log was never read");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// A world whose settings were left so.
fn remembering(change: impl FnOnce(&mut Settings)) -> World {
    let mut settings = Settings::default();
    change(&mut settings);
    World::new(settings, Arc::new(FakeData::default()))
}

/// The messages on screen.
fn told(cx: &mut VisualTestContext) -> Vec<(Kind, String)> {
    cx.run_until_parked();
    cx.update(|_, cx| {
        let messages = messages(cx).read(cx);
        let texts = messages.texts().into_iter();
        texts.map(|(kind, text)| (kind, text.to_owned())).collect()
    })
}
