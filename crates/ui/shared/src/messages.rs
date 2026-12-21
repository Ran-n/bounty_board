/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:13.361385
+ Revised: 	2026/12/21 09:00:31.695841
*/

//! Messages to the user, over everything at the bottom of the window: what was done, or what failed and why. Each
//! leaves after a while or with a click; a newer one goes above the older.

use crate::{
    Located,
    icons::{Icon, small_icon},
    motion,
    style::{ROUND, TEXT, column, row},
    theme,
};
use gpui::{
    App, AppContext, Context, Entity, Global, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use std::time::Duration;

const TARGET: &str = "bounty_board::window";
/// How long a message stays; a failure longer, since it takes reading.
const DONE_STAYS: Duration = Duration::from_millis(3500);
const FAILURE_STAYS: Duration = Duration::from_secs(6);
/// The most shown at once: the oldest goes when another comes.
const SHOWN: usize = 3;
const WIDEST: f32 = 560.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Done,
    Failure,
}

struct Message {
    id: usize,
    text: SharedString,
    kind: Kind,
}

/// The messages on screen, the newest last. The window's root view draws it over everything.
#[derive(Default)]
pub struct Messages {
    shown: Vec<Message>,
    last_id: usize,
}

struct Shared(Entity<Messages>);

impl Global for Shared {}

/// The window's messages, made the first time they are asked for.
pub fn messages(cx: &mut App) -> Entity<Messages> {
    if let Some(shared) = cx.try_global::<Shared>() {
        return shared.0.clone();
    }
    let messages = cx.new(|_| Messages::default());
    cx.set_global(Shared(messages.clone()));
    messages
}

/// Say that something was done.
pub fn show(text: impl Into<SharedString>, cx: &mut App) {
    tell(text.into(), Kind::Done, cx);
}

/// Say that something failed, and why.
pub fn error(text: impl Into<SharedString>, cx: &mut App) {
    let text = text.into();
    tracing::warn!(target: TARGET, "shown to user: {text}");
    tell(text, Kind::Failure, cx);
}

/// Say that something failed, when whoever caught it has logged it already: the words are shown, not logged again.
pub fn failure(text: impl Into<SharedString>, cx: &mut App) {
    tell(text.into(), Kind::Failure, cx);
}

/// Say how something went: `Ok` is what was done, `Err` what failed.
pub fn outcome(told: Result<String, String>, cx: &mut App) {
    match told {
        Ok(text) => show(text, cx),
        Err(text) => error(text, cx),
    }
}

/// The messages on screen, for the UI tests.
#[cfg(feature = "test-driver")]
pub(crate) fn told(cx: &App) -> serde_json::Value {
    let Some(shared) = cx.try_global::<Shared>() else {
        return serde_json::json!([]);
    };
    let texts = shared.0.read(cx).texts().into_iter();
    let texts = texts.map(|(kind, text)| serde_json::json!([format!("{kind:?}"), text]));
    texts.collect()
}

fn tell(text: SharedString, kind: Kind, cx: &mut App) {
    // The caller may be inside an update of the messages' own (a click on one): afterwards, then.
    let messages = messages(cx);
    cx.defer(move |cx| messages.update(cx, |messages, cx| messages.add(text, kind, cx)));
}

impl Messages {
    /// What is on screen, the newest last.
    pub fn texts(&self) -> Vec<(Kind, &str)> {
        let shown = self.shown.iter();
        shown
            .map(|message| (message.kind, message.text.as_ref()))
            .collect()
    }

    fn add(&mut self, text: SharedString, kind: Kind, cx: &mut Context<Self>) {
        // The same words again: the newer ones, not both.
        self.shown.retain(|message| message.text != text);
        self.last_id += 1;
        let id = self.last_id;
        self.shown.push(Message { id, text, kind });
        let extra = self.shown.len().saturating_sub(SHOWN);
        self.shown.drain(..extra);
        cx.notify();
        if !motion::is_driven(cx) {
            self.leave_later(id, kind, cx);
        }
    }

    fn leave_later(&self, id: usize, kind: Kind, cx: &mut Context<Self>) {
        let stays = match kind {
            Kind::Done => DONE_STAYS,
            Kind::Failure => FAILURE_STAYS,
        };
        cx.spawn(async move |messages, cx| {
            cx.background_executor().timer(stays).await;
            if messages
                .update(cx, |messages, cx| messages.dismiss(id, cx))
                .is_err()
            {
                tracing::debug!(target: TARGET, "a message left with its window");
            }
        })
        .detach();
    }

    fn dismiss(&mut self, id: usize, cx: &mut Context<Self>) {
        self.shown.retain(|message| message.id != id);
        cx.notify();
    }

    fn drawn(message: &Message, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = theme::active(cx);
        let (icon, fill, ink) = match message.kind {
            Kind::Done => (Icon::CheckCircle, palette.fg, palette.bg),
            Kind::Failure => (Icon::ErrorOutline, palette.red, palette.on(palette.red)),
        };
        let id = message.id;
        row()
            .id(("message", id))
            .gap_2()
            .max_w(px(WIDEST))
            .px_4()
            .py_2()
            .rounded(px(ROUND))
            .bg(fill)
            .text_color(ink)
            .text_size(px(TEXT))
            .shadow_md()
            .occlude()
            .cursor_pointer()
            .on_click(cx.listener(move |messages, _, _, cx| messages.dismiss(id, cx)))
            .child(small_icon(icon, ink))
            .child(div().min_w_0().child(message.text.clone()))
            .located(format!("message-{id}"))
    }
}

impl Render for Messages {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.shown.iter().map(|message| Self::drawn(message, cx));
        let shown: Vec<_> = shown.collect();
        column()
            .absolute()
            .bottom_0()
            .left_0()
            .w_full()
            .items_center()
            .gap_2()
            .px_4()
            .pb_4()
            .children(shown)
    }
}

/// Tells about a failure that repeats on every redraw (a locked vault, the map's tiles) once: it speaks again only
/// after a success in between.
#[derive(Debug, Default)]
pub struct FailureNotice {
    shown: bool,
}

impl FailureNotice {
    pub fn failed(&mut self, text: impl Into<SharedString>, cx: &mut App) {
        if !self.shown {
            self.shown = true;
            error(text, cx);
        }
    }

    pub fn succeeded(&mut self) {
        self.shown = false;
    }
}
