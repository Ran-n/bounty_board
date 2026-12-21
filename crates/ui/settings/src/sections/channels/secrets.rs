/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:20.890946
+ Revised: 	2026/12/20 22:50:27.483435
*/

//! The fields of the two secrets. The credential store answers in its own time, so they are read and saved in the
//! background, and say how it went.

use crate::{
    layout::TEXT,
    services::{Secret, SettingsData},
};
use bounty_board_i18n::t;
use bounty_board_settings::ports::SecretVaultError;
use bounty_board_ui_shared::{
    Loader,
    background::{self, Failures, Job, JobError},
    fields::{Outcome, SavingField, TextField, TextInput},
};
use gpui::{App, AppContext, Context, Entity, Window};
use std::{convert::Infallible, sync::Arc};

const TARGET: &str = "bounty_board::settings";
const SAVE_THREAD: &str = "bounty-board-save-secret";
const BOTH: [Secret; 2] = [Secret::SmtpPassword, Secret::TelegramToken];

/// How many saves of each secret had ended.
type Settled = [u32; 2];

/// What the credential store said, and which saves had ended when it was asked.
struct Read {
    values: [Result<String, SecretVaultError>; 2],
    asked: Settled,
}

/// One secret: what is saved, as far as is known, and its field.
struct Held {
    which: Secret,
    input: Entity<TextInput>,
    field: Entity<SavingField>,
    /// `None` until the credential store has been read, and when it can't be.
    saved: Option<String>,
    unreadable: bool,
    saving: bool,
    /// How many of its saves have ended: what was asked before the last of them is old.
    settled: u32,
}

pub(crate) struct Secrets {
    data: Arc<dyn SettingsData>,
    held: [Held; 2],
    reading: Loader<Self, Settled, Read>,
}

impl Secrets {
    pub fn new(data: Arc<dyn SettingsData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let held = BOTH.map(|which| Held::new(which, window, cx));
        let reader = Arc::clone(&data);
        let read = move |asked| {
            let values = BOTH.map(|which| reader.secret(which));
            Ok::<_, Infallible>(Read { values, asked })
        };
        Self {
            data,
            held,
            reading: Loader::new("the saved secrets", read, Self::show),
        }
    }

    fn held(&self, which: Secret) -> &Held {
        &self.held[index(which)]
    }

    /// Show what is saved and nothing said of an earlier try, and ask the credential store again. A secret on its way
    /// to it keeps its field.
    pub fn show_saved(&mut self, cx: &mut Context<Self>) {
        for held in self.held.iter_mut().filter(|held| !held.saving) {
            held.again(cx);
        }
        self.read(cx);
        cx.notify();
    }

    fn read(&self, cx: &mut Context<Self>) {
        let settled = self.held.each_ref().map(|held| held.settled);
        self.reading.request(settled, cx);
    }

    /// Show what was read, but for a secret that was being saved meanwhile: its own save says what is kept now.
    fn show(&mut self, read: Read, cx: &mut Context<Self>) {
        let answers = read.values.into_iter().zip(read.asked);
        for (held, (value, asked)) in self.held.iter_mut().zip(answers) {
            if let Err(error) = &value {
                tracing::error!(target: TARGET, "reading a saved secret failed: {error}");
            }
            if !held.saving && held.settled == asked {
                held.show(value, cx);
            }
        }
        cx.notify();
    }

    /// Start saving what was typed; its field hears how it went.
    fn save(&mut self, which: Secret, typed: &str, cx: &mut Context<Self>) -> Outcome {
        self.held[index(which)].saving = true;
        let (data, value) = (Arc::clone(&self.data), typed.trim().to_owned());
        let sent = value.clone();
        background::run(
            Job::new(SAVE_THREAD)
                .label("saving a secret")
                .failures(Failures::Bugs)
                .awaited_at_quit(),
            cx,
            move || data.save_secret(which, &sent),
            move |secrets, answer, cx| secrets.settle(which, answer.map(|()| value), cx),
        );
        Outcome::UnderWay
    }

    fn settle(
        &mut self,
        which: Secret,
        answer: Result<String, JobError<SecretVaultError>>,
        cx: &mut Context<Self>,
    ) {
        let held = &mut self.held[index(which)];
        held.saving = false;
        held.settled += 1;
        let outcome = match answer {
            Ok(value) => {
                held.saved = Some(value);
                held.unreadable = false;
                Outcome::Saved
            }
            Err(JobError::Expected(_)) => Outcome::Refused("settings.secret.save_failed".into()),
            Err(JobError::Bug) => Outcome::Refused("failure.bug".into()),
        };
        let (field, known) = (held.field.clone(), held.is_read());
        if !known {
            self.read(cx); // not saved, and what was read meanwhile was left out: what is kept is still to be told
        }
        field.update(cx, |field, cx| field.settle(outcome, cx));
        cx.notify();
    }

    /// The field of `which` as drawn.
    pub fn drawn(&self, which: Secret, cx: &App) -> TextField {
        let held = self.held(which);
        let (label, hint) = (held.label(), held.hint());
        let field = held.field.read(cx);
        let drawn = field.field().label(label).hint(hint).width(TEXT);
        match held.help(field) {
            Some(help) => drawn.help(help),
            None => drawn,
        }
    }
}

fn index(which: Secret) -> usize {
    match which {
        Secret::SmtpPassword => 0,
        Secret::TelegramToken => 1,
    }
}

impl Held {
    fn new(which: Secret, window: &mut Window, cx: &mut Context<Secrets>) -> Self {
        let id = match which {
            Secret::SmtpPassword => "email-password",
            Secret::TelegramToken => "telegram-token",
        };
        let input = cx.new(|cx| TextInput::new(id, "", window, cx).masked());
        Self {
            which,
            field: saving(which, &input, cx),
            input,
            saved: None,
            unreadable: false,
            saving: false,
            settled: 0,
        }
    }

    fn show(&mut self, value: Result<String, SecretVaultError>, cx: &mut Context<Secrets>) {
        self.unreadable = value.is_err();
        if let Ok(value) = value {
            self.field
                .update(cx, |field, cx| field.saved_elsewhere(&value, cx));
            self.saved = Some(value);
        }
    }

    fn again(&mut self, cx: &mut Context<Secrets>) {
        let value = self.saved.clone().unwrap_or_default();
        self.input
            .update(cx, |input, cx| input.set_text(&value, cx));
        self.field = saving(self.which, &self.input, cx);
    }

    fn label(&self) -> String {
        match self.which {
            Secret::SmtpPassword => t("settings.channels.app_password"),
            Secret::TelegramToken => t("settings.channels.bot_token"),
        }
    }

    /// Where the secret shown is kept, or that it can't be read, which has no room in the field; unless `field` has
    /// something else to say.
    fn help(&self, field: &SavingField) -> Option<String> {
        let at_rest = field.error().is_none() && !field.just_saved() && !self.saving;
        let is_saved = self.saved.as_ref().is_some_and(|saved| !saved.is_empty());
        let key = if self.unreadable {
            "settings.secret.unavailable"
        } else if is_saved {
            "settings.secret.saved"
        } else {
            return None;
        };
        at_rest.then(|| t(key))
    }

    /// What an empty field says; nothing until it is known that nothing is saved.
    fn hint(&self) -> String {
        if self.is_read() && !self.unreadable {
            t("settings.secret.not_saved")
        } else {
            String::new()
        }
    }

    /// It is known what is saved, or that it can't be.
    fn is_read(&self) -> bool {
        self.unreadable || self.saved.is_some()
    }
}

fn saving(
    which: Secret,
    input: &Entity<TextInput>,
    cx: &mut Context<Secrets>,
) -> Entity<SavingField> {
    let (input, secrets) = (input.clone(), cx.weak_entity());
    let save = move |typed: &str, cx: &mut App| {
        let started = secrets.update(cx, |secrets, cx| secrets.save(which, typed, cx));
        started.unwrap_or_else(|error| {
            tracing::error!(target: TARGET, "a secret was typed in a tab that is gone: {error:#}");
            Outcome::Refused("failure.bug".into())
        })
    };
    cx.new(|cx| SavingField::new(input, save, cx))
}

#[cfg(feature = "test-driver")]
impl Secrets {
    pub fn told(&self, window: &Window, cx: &App) -> serde_json::Value {
        let told = |held: &Held| {
            let field = held.field.read(cx);
            let input = held.input.read(cx);
            serde_json::json!({
                "shown": input.shown(), "focused": input.is_focused(window), "error": field.error(),
                "hint": held.hint(), "help": held.help(field), "saving": held.saving,
                "saved": field.just_saved(), "read": held.is_read(),
            })
        };
        self.held.iter().map(told).collect()
    }
}

#[cfg(test)]
impl Secrets {
    pub fn field(&self, which: Secret) -> &Entity<SavingField> {
        &self.held(which).field
    }
}
