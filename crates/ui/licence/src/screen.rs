/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:10.605746
+ Revised: 	2026/12/22 18:32:01.723585
*/

//! The screen: what is typed, what was last said of the licence, and the question to the server under way.

mod draw;

use crate::{OpenLink, Services, TARGET};
use bounty_board_licence::{
    LicenceKind, LicenceStatus, Tone, normalize_key,
    words::{LONGEST_KEY, SUPPORT_EMAIL, tone_of, words},
};
#[cfg(feature = "test-driver")]
use bounty_board_ui_shared::driver::Inspect;
use bounty_board_ui_shared::{
    background::{self, Job, JobError},
    fields::{InputEvent, TextInput},
    links,
};
use gpui::{
    AnyWindowHandle, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, Window,
};
use std::{rc::Rc, sync::Arc};

const ACTIVATION_THREAD: &str = "bounty-board-licence-activation";
const CHECK_THREAD: &str = "bounty-board-licence-check";

/// The licence holds: a key was activated here, or the saved one confirmed. The tabs may open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Licensed;

impl EventEmitter<Licensed> for LicenceScreen {}

/// What the screen says: the fact, worded as it is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Said {
    Status(LicenceStatus),
    /// The activation couldn't be saved on this computer.
    NotSaved,
    /// The check came to no answer.
    NotChecked,
    /// Something went wrong inside the app.
    Bug,
}

impl Said {
    pub(crate) fn text(&self) -> String {
        let email: [(&str, &dyn std::fmt::Display); 1] = [("email", &SUPPORT_EMAIL)];
        match self {
            Self::Status(status) => words().status_text(status),
            Self::NotSaved => bounty_board_i18n::t_with("licence.save_failed", &email),
            Self::NotChecked => bounty_board_i18n::t("licence.check_failed"),
            Self::Bug => bounty_board_i18n::t("failure.bug"),
        }
    }

    pub(crate) fn tone(&self) -> Tone {
        match self {
            Self::Status(status) => tone_of(status.kind),
            Self::NotSaved | Self::NotChecked | Self::Bug => Tone::Problem,
        }
    }
}

/// What the licence server is being asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asking {
    Nothing,
    Something,
}

pub struct LicenceScreen {
    services: Services,
    key: Entity<TextInput>,
    said: Said,
    /// "Check now" is offered: the saved licence only needs confirming.
    confirmable: bool,
    asking: Asking,
    window: AnyWindowHandle,
    /// Where the licence stood when the screen last looked: a check that tells nobody (one from Settings) is followed
    /// as the screen is drawn.
    seen: LicenceStatus,
    open_link: OpenLink,
}

impl LicenceScreen {
    pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let status = services.data.status();
        let key = cx.new(|cx| TextInput::new("licence-key", "", window, cx));
        if !status.licensed() {
            window.focus(&key.read(cx).focus_handle()); // made in advance, it must not take the tabs' keys
        }
        cx.subscribe(&key, |screen, key, event, cx| match event {
            InputEvent::Submitted => screen.activate(cx),
            InputEvent::Changed => cut(&key, cx),
            InputEvent::Left => {}
        })
        .detach();
        let screen = Self {
            confirmable: status.kind == LicenceKind::NeedsCheck,
            seen: status.clone(),
            said: Said::Status(status),
            services,
            key,
            asking: Asking::Nothing,
            window: window.window_handle(),
            open_link: Rc::new(|url: &str, cx: &mut App| links::open_in_windows_default(url, cx)),
        };
        screen.listen(cx);
        screen
    }

    /// Links open with `open`, in the browser picked in Settings, rather than in the Windows default.
    pub fn set_link_opener(&mut self, open: OpenLink) {
        self.open_link = open;
    }

    /// Open the licence server's page on how to get a key.
    pub(crate) fn open_apply_page(&self, cx: &mut App) {
        if let Some(page) = self.services.data.apply_page() {
            tracing::info!(target: TARGET, "how to get a key opened");
            (self.open_link)(&page, cx);
        }
    }

    /// Say where the licence stands, when the model says otherwise than the screen last saw: as it is drawn, so even a
    /// check nobody was told of shows. What an answer said stays until the licence itself changes.
    pub(crate) fn follow_model(&mut self) {
        if self.asking == Asking::Something {
            return;
        }
        let status = self.services.data.status();
        if status != self.seen {
            self.seen = status.clone();
            self.confirmable = status.kind == LicenceKind::NeedsCheck;
            self.said = Said::Status(status);
        }
    }

    /// Hear of what the daily check finds, from now on.
    fn listen(&self, cx: &mut Context<Self>) {
        let (sender, changes) = async_channel::unbounded();
        self.services.data.on_change(Arc::new(move || {
            if sender.try_send(()).is_err() {
                tracing::debug!(target: TARGET, "the licence screen is gone; nobody is told of a change");
            }
        }));
        cx.spawn(async move |screen, cx| {
            while changes.recv().await.is_ok() {
                if screen.update(cx, Self::look_again).is_err() {
                    return; // the window is gone
                }
            }
        })
        .detach();
    }

    /// Say where the licence stands now; an answer to the user's own question comes by itself.
    fn look_again(&mut self, cx: &mut Context<Self>) {
        if self.asking == Asking::Nothing {
            let status = self.services.data.status();
            let locked = !status.licensed();
            self.say_status(status, cx);
            if locked {
                self.focus_key(cx);
            }
        }
    }

    fn say_status(&mut self, status: LicenceStatus, cx: &mut Context<Self>) {
        self.confirmable = status.kind == LicenceKind::NeedsCheck;
        self.said = Said::Status(status);
        self.seen = self.services.data.status();
        cx.notify();
    }

    fn set_asking(&mut self, asking: Asking, cx: &mut Context<Self>) {
        self.asking = asking;
        let free = asking == Asking::Nothing;
        self.key
            .update(cx, |key, cx| key.set_availability(free, cx));
        cx.notify();
    }

    /// Activate the key typed; one that can't be a key is refused without asking the server.
    pub(crate) fn activate(&mut self, cx: &mut Context<Self>) {
        if self.asking == Asking::Something {
            return;
        }
        let typed = self.key.read(cx).text().to_owned();
        if normalize_key(&typed).is_none() {
            self.say_status(LicenceStatus::of(LicenceKind::InvalidKey), cx);
            self.focus_key(cx);
            return;
        }
        self.set_asking(Asking::Something, cx);
        let data = Arc::clone(&self.services.data);
        background::run(
            Job::new(ACTIVATION_THREAD).label("licence activation"),
            cx,
            move || data.activate(&typed),
            |screen, answer, cx| screen.answered(answer, Said::NotSaved, cx),
        );
    }

    /// Ask the server whether the saved licence still holds.
    pub(crate) fn check_now(&mut self, cx: &mut Context<Self>) {
        if self.asking == Asking::Something {
            return;
        }
        self.set_asking(Asking::Something, cx);
        let data = Arc::clone(&self.services.data);
        background::run(
            Job::new(CHECK_THREAD).label("licence check"),
            cx,
            move || data.check(),
            |screen, answer, cx| screen.answered(answer, Said::NotChecked, cx),
        );
    }

    /// The server's answer, or that there was none, which is said as `failed`.
    fn answered<E>(
        &mut self,
        answer: Result<LicenceStatus, JobError<E>>,
        failed: Said,
        cx: &mut Context<Self>,
    ) {
        self.set_asking(Asking::Nothing, cx);
        match answer {
            Ok(status) if status.licensed() => {
                self.key.update(cx, |key, cx| key.set_text("", cx)); // if the screen comes back, it asks anew
                self.say_status(status, cx);
                cx.emit(Licensed);
                return;
            }
            Ok(status) => self.say_status(status, cx),
            Err(JobError::Expected(_)) => self.said = failed,
            Err(JobError::Bug) => self.said = Said::Bug,
        }
        self.seen = self.services.data.status();
        self.focus_key(cx);
    }

    /// Back to the key field, so a corrected key can be typed: a click or the answer took the keyboard away.
    pub(crate) fn focus_key(&self, cx: &mut Context<Self>) {
        let (window, focus) = (self.window, self.key.read(cx).focus_handle());
        cx.defer(move |cx| {
            if let Err(error) = window.update(cx, |_, window, _| window.focus(&focus)) {
                tracing::info!(target: TARGET, "key field not focused: window already closed ({error:#})");
            }
        });
    }
}

/// Nothing past the longest key stays in the field.
fn cut(key: &Entity<TextInput>, cx: &mut Context<LicenceScreen>) {
    let text = key.read(cx).text();
    if let Some((end, _)) = text.char_indices().nth(LONGEST_KEY) {
        let kept = text[..end].to_owned();
        key.update(cx, |key, cx| key.set_text(&kept, cx));
    }
}

/// The keyboard's place on the screen: the key field, given it whenever the window shows the screen again.
impl Focusable for LicenceScreen {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.key.read(cx).focus_handle()
    }
}

#[cfg(feature = "test-driver")]
impl Inspect for LicenceScreen {
    fn inspect(&self, window: &Window, cx: &gpui::App) -> serde_json::Value {
        let key = self.key.read(cx);
        serde_json::json!({
            "message": self.said.text(), "problem": self.said.tone() == Tone::Problem,
            "key": key.text(), "focused": key.is_focused(window),
            "confirmable": self.confirmable, "asking": self.asking == Asking::Something,
            "licensed": self.services.data.status().licensed(),
            "apply_page": self.services.data.apply_page(),
        })
    }
}

#[cfg(test)]
impl LicenceScreen {
    pub(crate) fn key(&self) -> &Entity<TextInput> {
        &self.key
    }

    pub(crate) fn said(&self) -> &Said {
        &self.said
    }

    pub(crate) fn is_confirmable(&self) -> bool {
        self.confirmable
    }

    pub(crate) fn is_asking(&self) -> bool {
        self.asking == Asking::Something
    }
}
