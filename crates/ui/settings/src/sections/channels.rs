/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:20.443613
+ Revised: 	2026/12/21 21:08:27.346265
*/

//! How alerts reach the user: Windows notifications, email and Telegram. Passwords and tokens go to the system's
//! credential store, never to settings.json; their fields show them masked, with an eye to reveal them.

mod secrets;

use crate::{
    Services,
    kept::{Kept, Number, Text},
    layout::{NARROW, NUMBER, TEXT, fields, group, labelled, rule},
    services::Secret,
};
use bounty_board_i18n::t;
use bounty_board_settings::Settings;
use bounty_board_ui_shared::{
    Icon, Located,
    controls::{Button, Switch, section},
    settings::save,
    telegram_chat::ChatDetector,
};
use gpui::{
    AnyElement, AppContext, Context, Div, Entity, IntoElement, ParentElement, Render, Styled,
    Window, div,
};
use secrets::Secrets;
use std::sync::Arc;

/// A way for alerts to reach the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Channel {
    Toast,
    Email,
    Telegram,
}

impl Channel {
    fn setting(self, settings: &mut Settings) -> &mut bool {
        match self {
            Self::Toast => &mut settings.toast_enabled,
            Self::Email => &mut settings.email.enabled,
            Self::Telegram => &mut settings.telegram.enabled,
        }
    }

    fn is_on(self, settings: &Settings) -> bool {
        match self {
            Self::Toast => settings.toast_enabled,
            Self::Email => settings.email.enabled,
            Self::Telegram => settings.telegram.enabled,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Toast => "toast",
            Self::Email => "email",
            Self::Telegram => "telegram",
        }
    }
}

pub(crate) struct Channels {
    services: Services,
    sender: Kept,
    recipient: Kept,
    host: Kept,
    port: Kept,
    chat: Kept,
    detector: Entity<ChatDetector>,
    secrets: Entity<Secrets>,
}

impl Channels {
    pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = &services.settings;
        let [sender, recipient, host, chat] =
            texts().map(|text| Kept::text(text, settings, window, cx));
        let port = Number {
            id: "email-port",
            range: 1..=65535,
            read: |settings| settings.email.smtp_port,
            write: |settings, port| settings.email.smtp_port = port,
        };
        let port = Kept::number(port, settings, window, cx);
        let secrets = cx.new(|cx| Secrets::new(Arc::clone(&services.data), window, cx));
        Self {
            services,
            sender,
            recipient,
            host,
            port,
            chat,
            detector: cx.new(|_| ChatDetector::default()),
            secrets,
        }
    }

    /// Every field holds what is saved; the chat's is left alone while Telegram is asked, as the answer goes into it.
    pub fn show_saved(&mut self, cx: &mut Context<Self>) {
        let texts = [&mut self.sender, &mut self.recipient, &mut self.host];
        for field in texts.into_iter().chain([&mut self.port]) {
            field.show_saved(cx);
        }
        if !self.detector.read(cx).is_asking() {
            self.chat.show_saved(cx);
        }
        self.secrets.update(cx, Secrets::show_saved);
        cx.notify();
    }

    pub fn switch(&mut self, channel: Channel, on: &bool, cx: &mut Context<Self>) {
        let settings = &*self.services.settings;
        let _told = save(settings, |settings| *channel.setting(settings) = *on, cx);
        cx.notify();
    }

    /// Put the chat of the last message to the bot in its field, and save it.
    pub fn detect(&mut self, cx: &mut Context<Self>) {
        let data = Arc::clone(&self.services.data);
        let field = self.chat.field();
        self.detector.update(cx, |detector, cx| {
            detector.detect(move || data.find_telegram_chat(), field, cx);
        });
    }

    fn switch_drawn(&self, channel: Channel, cx: &Context<Self>) -> Div {
        let on = channel.is_on(&self.services.settings.current());
        let name = channel.name();
        let label = t(&format!("settings.channels.{name}"));
        let switch = Switch::new(format!("channel-{name}"), label, on)
            .on_change(cx.listener(move |this, on, _, cx| this.switch(channel, on, cx)));
        div().flex().child(switch)
    }

    fn email(&self, cx: &Context<Self>) -> Div {
        let text = |field: &Kept, label: &str| -> AnyElement {
            let field = field.drawn(cx).label(t(label));
            field.width(TEXT).into_any_element()
        };
        let port = self.port.drawn(cx).label(t("settings.channels.port"));
        let addresses = [
            text(&self.sender, "settings.channels.from"),
            text(&self.recipient, "settings.channels.to"),
        ];
        let server = [
            text(&self.host, "settings.channels.smtp_host"),
            port.width(NUMBER).into_any_element(),
        ];
        let password = self.secrets.read(cx).drawn(Secret::SmtpPassword, cx);
        group()
            .child(self.switch_drawn(Channel::Email, cx))
            .child(fields(addresses))
            .child(fields(server))
            .child(password)
    }

    fn telegram(&self, cx: &Context<Self>) -> Div {
        let chat = self.chat.drawn(cx);
        let detect = self
            .detector
            .read(cx)
            .button("telegram-detect", t("settings.channels.detect"))
            .quiet()
            .icon(Icon::Search)
            .on_click(cx.listener(|this, _, _, cx| this.detect(cx)));
        let detect = Button::into_any_element(detect);
        let token = self.secrets.read(cx).drawn(Secret::TelegramToken, cx);
        let chat = chat.width(NARROW).into_any_element();
        group()
            .child(self.switch_drawn(Channel::Telegram, cx))
            .child(token)
            .child(labelled(
                t("settings.channels.chat_id"),
                fields([chat, detect]),
                cx,
            ))
    }
}

/// The sender, the recipient, the server and the chat.
fn texts() -> [Text; 4] {
    let sender = Text {
        id: "email-from",
        read: |settings| settings.email.sender.clone(),
        write: |settings, typed| typed.trim().clone_into(&mut settings.email.sender),
    };
    let recipient = Text {
        id: "email-to",
        read: |settings| settings.email.recipient.clone(),
        write: |settings, typed| typed.trim().clone_into(&mut settings.email.recipient),
    };
    let host = Text {
        id: "email-host",
        read: |settings| settings.email.smtp_host.clone(),
        write: |settings, typed| typed.trim().clone_into(&mut settings.email.smtp_host),
    };
    let chat = Text {
        id: "telegram-chat",
        read: |settings| settings.telegram.chat_id.clone(),
        write: |settings, typed| typed.trim().clone_into(&mut settings.telegram.chat_id),
    };
    [sender, recipient, host, chat]
}

impl Render for Channels {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        section(
            &t("settings.channels.title"),
            Some(t("settings.channels.note")),
            cx,
        )
        .child(self.switch_drawn(Channel::Toast, cx))
        .child(rule(cx))
        .child(self.email(cx))
        .child(rule(cx))
        .child(self.telegram(cx))
        .located("settings-channels")
    }
}

#[cfg(feature = "test-driver")]
impl Channels {
    pub fn told(&self, window: &Window, cx: &gpui::App) -> serde_json::Value {
        let chat = self.chat.field().read(cx);
        serde_json::json!({
            "detecting": self.detector.read(cx).is_asking(),
            "chat": chat.input().read(cx).text(),
            "secrets": self.secrets.read(cx).told(window, cx),
        })
    }
}

#[cfg(test)]
impl Channels {
    pub fn secrets(&self) -> &Entity<Secrets> {
        &self.secrets
    }

    /// The mail account's fields: from, to, the server and its port, in the order they are drawn.
    #[cfg(test)]
    pub fn mail_fields(&self) -> [&Kept; 4] {
        [&self.sender, &self.recipient, &self.host, &self.port]
    }

    pub fn chat(&self) -> &Kept {
        &self.chat
    }
}
