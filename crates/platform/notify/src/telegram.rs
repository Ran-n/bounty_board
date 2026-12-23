/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:22.866284
+ Revised: 	2026/12/23 15:00:22.981519
*/

//! Telegram notifications through the Bot API.
//!
//! The bot token lives in the credential store. [`TelegramNotifier::find_chat_id`] reads the bot's recent updates
//! so the user only has to message the bot once and press a button.
//!
//! Each alert is its own message. One with a picture goes as a photo, uploaded as a JPEG ([`PhotoSource`]), with
//! the text as its caption; text too long for a caption follows the photo (captioned with the title) as a message
//! of its own. When the picture can't be had or sent, the text is sent alone. A burst of messages that hits
//! Telegram's rate limit waits as long as Telegram asks and tries again.

mod api;
mod chats;

use crate::photos::PhotoSource;
use api::{Call, Upload};
use bounty_board_alerts::{Batching, ChatFinder, Message, Notifier, NotifyError, PersonalNotifier};
use bounty_board_http::Client;
use bounty_board_settings::{SecretVault, Settings};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

const TARGET: &str = "bounty_board::notify::telegram";

/// The Bot API's address.
pub const API: &str = "https://api.telegram.org";

/// Characters of a message at most.
pub const MAX_TEXT: usize = 4096;

/// Characters of a photo's caption at most.
pub const MAX_CAPTION: usize = 1024;

/// Waits a rate limit asks for.
type Sleep = dyn Fn(Duration) + Send + Sync;

/// The Telegram channel.
pub struct TelegramNotifier {
    secrets: Arc<dyn SecretVault>,
    client: Client,
    photos: Option<Arc<dyn PhotoSource>>,
    api: String,
    sleep: Arc<Sleep>,
}

impl TelegramNotifier {
    /// Without photos, Telegram fetches each picture from its address itself.
    pub fn new(secrets: Arc<dyn SecretVault>, client: Client) -> Self {
        // A quit ends the wait a rate limit asks for, as it ends the client's own.
        let stopper = client.stopper().clone();
        Self {
            secrets,
            client,
            photos: None,
            api: API.to_owned(),
            sleep: Arc::new(move |wait| {
                stopper.wait(wait);
            }),
        }
    }

    /// The same channel, uploading each picture from `photos`.
    pub fn with_photos(self, photos: Arc<dyn PhotoSource>) -> Self {
        Self {
            photos: Some(photos),
            ..self
        }
    }

    /// The same channel, talking to the Bot API at `api` (a local stand-in in tests).
    pub fn with_api(self, api: &str) -> Self {
        Self {
            api: api.trim_end_matches('/').to_owned(),
            ..self
        }
    }

    /// The same channel, waiting out a rate limit with `sleep`.
    pub fn with_sleep(self, sleep: impl Fn(Duration) + Send + Sync + 'static) -> Self {
        Self {
            sleep: Arc::new(sleep),
            ..self
        }
    }

    fn call(&self, method: &str, payload: &Value) -> Result<Value, NotifyError> {
        self.caller().call(method, &Upload::Json(payload))
    }

    fn caller(&self) -> Call<'_> {
        Call {
            secrets: self.secrets.as_ref(),
            client: &self.client,
            api: &self.api,
            sleep: self.sleep.as_ref(),
        }
    }

    fn send_photo(&self, address: &str, image: &str, caption: &str) -> Result<(), NotifyError> {
        let caller = self.caller();
        match &self.photos {
            None => {
                let payload = json!({"chat_id": address, "caption": caption, "photo": image});
                caller.call("sendPhoto", &Upload::Json(&payload))?;
            }
            Some(photos) => {
                let jpeg = photos.jpeg(image)?;
                let fields = [("chat_id", address), ("caption", caption)];
                caller.call(
                    "sendPhoto",
                    &Upload::Photo {
                        fields: &fields,
                        jpeg: &jpeg,
                    },
                )?;
            }
        }
        Ok(())
    }

    /// Sends the picture with `text` as its caption when it fits; `true` when the text needs no message of its
    /// own after it.
    fn photo_first(&self, address: &str, message: &Message, text: &str) -> bool {
        let fits = text.chars().count() <= MAX_CAPTION;
        let caption: String = if fits {
            text.to_owned()
        } else {
            message.title.chars().take(MAX_CAPTION).collect()
        };
        match self.send_photo(address, &message.image, &caption) {
            Ok(()) => {
                tracing::info!(target: TARGET, "telegram photo sent: {} alert(s)", message.headlines.len());
                fits
            }
            Err(error) => {
                tracing::warn!(target: TARGET, "telegram couldn't send the picture, sending the text alone: {error}");
                false
            }
        }
    }
}

impl Notifier for TelegramNotifier {
    fn channel(&self) -> &str {
        "telegram"
    }

    fn batching(&self) -> Batching {
        Batching::PerAlert
    }

    fn is_enabled(&self, settings: &Settings) -> bool {
        settings.telegram.enabled && !settings.telegram.chat_id.is_empty()
    }

    fn send(&self, message: &Message, settings: &Settings) -> Result<(), NotifyError> {
        self.send_to(&settings.telegram.chat_id, message, settings)
    }
}

impl PersonalNotifier for TelegramNotifier {
    /// Sends to chat `address` through the bot.
    fn send_to(
        &self,
        address: &str,
        message: &Message,
        _settings: &Settings,
    ) -> Result<(), NotifyError> {
        let mut text = format!("{}\n\n{}", message.title, message.body);
        if !message.link.is_empty() {
            text = format!("{text}\n\n{}", message.link);
        }
        if !message.image.is_empty() && self.photo_first(address, message, &text) {
            return Ok(());
        }
        if text.chars().count() > MAX_TEXT {
            text = text.chars().take(MAX_TEXT - 1).chain(['…']).collect();
        }
        let payload = json!({"chat_id": address, "text": text, "link_preview_options": {"is_disabled": true}});
        self.call("sendMessage", &payload)?;
        tracing::info!(target: TARGET, "telegram message sent: {} alert(s)", message.headlines.len());
        Ok(())
    }

    fn main_address(&self, settings: &Settings) -> String {
        if self.is_enabled(settings) {
            settings.telegram.chat_id.clone()
        } else {
            String::new()
        }
    }
}

impl ChatFinder for TelegramNotifier {
    fn find_chat_id(&self) -> Result<String, NotifyError> {
        let result = self.call("getUpdates", &chats::request())?;
        Ok(chats::newest(&result))
    }
}
