/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:18.917234
+ Revised: 	2026/12/20 12:26:05.352176
*/

//! What a driven window does with each request.

use super::{
    TARGET,
    given::{self, Given},
    personal::Personal,
    reader, registry,
    show::{self, Show},
};
use crate::theme::{self, Brightness};
use gpui::{AnyWindowHandle, App, AppContext, AsyncApp, Keystroke, Window, px, size};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{path::PathBuf, rc::Rc};

/// One line of the tests' side of the protocol: `{"id": 1, "command": "state"}`.
#[derive(Deserialize)]
pub(super) struct Request {
    id: u64,
    #[serde(flatten)]
    command: Command,
}

impl Request {
    pub(super) fn id(&self) -> u64 {
        self.id
    }
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
enum Command {
    /// Where every named element is, and what the page says of itself.
    State,
    /// Makes the window's inside this big, in gpui's pixels.
    Resize { width: f32, height: f32 },
    /// A shortcut such as `ctrl-a`, handed to gpui as a key press would be.
    Key { keys: String },
    /// Answers once all that was posted before was handled and the frame it made was handed to the system.
    Presented,
    /// Draws the window in this theme, look and language, so one window takes every baseline of a page.
    Look {
        theme: String,
        appearance: Appearance,
        language: String,
    },
    /// Shows the whole app so, through its own settings ([`on_show`](super::on_show)).
    Show(Show),
    /// What the clipboard holds from now on: the window's own, never the user's.
    Clipboard { text: String },
    /// What the next file dialog answers.
    SaveTo { path: PathBuf },
}

/// The system's look, as a test asks for it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    Dark,
    Light,
}

impl From<Appearance> for Brightness {
    fn from(appearance: Appearance) -> Self {
        match appearance {
            Appearance::Dark => Self::Dark,
            Appearance::Light => Self::Light,
        }
    }
}

/// Start answering the tests for `window`; `inspect` is what its page says of itself in `state`. Its root view
/// calls [`begin_frame`](crate::begin_frame) first in every `render`. `inspect` runs while the window is being
/// updated, so it reads entities it was given, never the window's handle. It is asked after each frame is drawn: a change
/// that forgets `cx.notify()` shows neither on the screen nor here.
pub fn attach(
    window: AnyWindowHandle,
    inspect: impl Fn(&Window, &App) -> Value + 'static,
    cx: &mut App,
) {
    given::start(cx);
    let (sender, requests) = async_channel::unbounded();
    if let Err(error) = reader::start(sender) {
        tracing::error!(target: TARGET, %error, "the driver's reader could not start");
        return;
    }
    let asked = cx.update_window(window, |_, window, cx| {
        registry::inspect_with(Rc::new(inspect), window, cx);
    });
    if let Err(error) = asked {
        tracing::error!(target: TARGET, "the window can't be driven: {error:#}");
        return;
    }
    cx.spawn(async move |cx: &mut AsyncApp| {
        while let Ok(request) = requests.recv().await {
            let id = request.id;
            let ran = cx.update_window(window, |_, window, cx| run(request, window, cx));
            if ran.is_err() {
                refuse(id, "the window is gone");
                return;
            }
        }
        // The test closed its end (or died): nobody is left to close the window.
        tracing::info!(target: TARGET, "the tests closed the driver's input; quitting");
        if let Err(error) = cx.update(|cx| cx.quit()) {
            tracing::debug!(target: TARGET, %error, "the application had already ended");
        }
    })
    .detach();
}

fn run(request: Request, window: &mut Window, cx: &mut App) {
    let id = request.id;
    match request.command {
        Command::State => {
            let state = registry::snapshot(cx);
            let personal = Personal::of_this_pc().refuse_in(&state);
            answer(id, personal.map(|()| state));
        }
        Command::Resize { width, height } => {
            window.resize(size(px(width), px(height)));
            done(id, &Value::Null);
        }
        Command::Key { keys } => press(id, &keys, window, cx),
        Command::Presented => presented(id, window),
        Command::Look {
            theme,
            appearance,
            language,
        } => {
            bounty_board_i18n::choose(&language);
            theme::activate(&theme, appearance.into(), cx);
            done(id, &Value::Null);
        }
        Command::Show(asked) => answer(id, show::show(&asked, window, cx).map(|()| Value::Null)),
        Command::Clipboard { text } => {
            cx.global_mut::<Given>().clipboard = Some(text);
            done(id, &Value::Null);
        }
        Command::SaveTo { path } => {
            cx.global_mut::<Given>().save_to = Some(path);
            done(id, &Value::Null);
        }
    }
}

/// The key goes after this update, so its action can reach every view; the answer goes once it has, so a test
/// that looks next sees what it did.
fn press(id: u64, keys: &str, window: &mut Window, cx: &mut App) {
    match Keystroke::parse(keys) {
        Ok(keystroke) => window.defer(cx, move |window, cx| {
            window.dispatch_keystroke(keystroke, cx);
            done(id, &Value::Null);
        }),
        Err(error) => refuse(id, &format!("not a key: {error}")),
    }
}

/// Windows asks a window for a frame only once no message waits for it: by then everything posted before has been
/// handled. The frame after that one begins when the first was handed over.
fn presented(id: u64, window: &Window) {
    window.on_next_frame(move |window, _| {
        window.on_next_frame(move |_, _| done(id, &Value::Null));
    });
}

fn answer(id: u64, result: Result<Value, String>) {
    match result {
        Ok(value) => done(id, &value),
        Err(error) => refuse(id, &error),
    }
}

fn done(id: u64, answer: &Value) {
    reader::reply(&json!({"id": id, "ok": answer}));
}

pub(super) fn refuse(id: u64, error: &str) {
    reader::reply(&json!({"id": id, "error": error}));
}
