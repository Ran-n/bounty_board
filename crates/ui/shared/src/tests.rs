/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:14.159679
+ Revised: 	2026/12/20 17:50:20.836431
*/

//! What has no look: work off the UI thread, reading, settings, links, the clipboard and messages, in gpui's own
//! test application. What is drawn and clicked is tested on the gallery (`tests/gallery`).

mod background;
mod cards;
mod links;
mod loading;
mod messages;
mod picking;
mod pictures;
mod saving;
mod settings;
mod source_rules;
mod telegram;
mod typing;

use crate::messages::{Kind, messages as shown_messages};
use bounty_board_settings::{LoadProblem, testing::FakeSettings};
use gpui::{Context, Entity, IntoElement, Render, TestAppContext, VisualTestContext, Window, div};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// How a setting that isn't saved is told.
const REFUSED: &str = "Could not save the setting:";

/// Settings whose file was locked at start-up: the one change that is refused at once.
fn locked() -> Arc<FakeSettings> {
    let settings = FakeSettings::default();
    *settings.problem.lock().expect("the problem") = Some(LoadProblem::Locked);
    Arc::new(settings)
}

/// A view for what needs one.
struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// A window on a [`Blank`], in English.
fn window(cx: &mut TestAppContext) -> (Entity<Blank>, &mut VisualTestContext) {
    bounty_board_i18n::choose("en");
    cx.add_window_view(|_, _| Blank)
}

/// Runs what waits on the UI thread until `done`: gpui's test application doesn't wait for other threads.
fn until(cx: &mut TestAppContext, what: &str, mut done: impl FnMut(&mut TestAppContext) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(Instant::now() < deadline, "{what} never came");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The messages on screen.
fn told(cx: &mut TestAppContext) -> Vec<(Kind, String)> {
    cx.run_until_parked();
    cx.update(|cx| {
        let messages = shown_messages(cx).read(cx);
        let texts = messages.texts().into_iter();
        texts.map(|(kind, text)| (kind, text.to_owned())).collect()
    })
}
