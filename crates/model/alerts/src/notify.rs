/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:15.434201
+ Revised: 	2026/12/15 20:24:15.434201
*/

//! Ports: every channel (toast, email, Telegram) implements [`Notifier`] and fails with [`NotifyError`] when
//! delivery fails. Email and Telegram are also [`PersonalNotifier`]s, sending a player their own alerts. A
//! channel that is per alert gets each alert of a batch as its own message.

use bounty_board_settings::Settings;

/// A channel failed to deliver a message: why, in words for the user (the details are in the log).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct NotifyError(pub String);

/// One delivery: a short headline list for toasts plus the full text for email/Telegram.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Message {
    pub title: String,
    pub headlines: Vec<String>,
    pub body: String,
    pub link: String,
    /// URL of a picture of what the message is about (a product, a tournament's prize); empty when there is
    /// none.
    pub image: String,
}

/// How a channel sends a batch of alerts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Batching {
    /// One message for the whole batch (a toast, an email).
    Together,
    /// Each alert of a batch as its own message (a chat reads better so, and each can carry its picture).
    PerAlert,
}

/// A channel every alert can go out on.
pub trait Notifier: Send + Sync {
    /// The channel's name, which names its deliveries (`toast`, `email`, `telegram`).
    fn channel(&self) -> &str;

    fn batching(&self) -> Batching;

    fn is_enabled(&self, settings: &Settings) -> bool;

    fn send(&self, message: &Message, settings: &Settings) -> Result<(), NotifyError>;
}

/// A channel that can also reach a player at their own address, through the account set up in settings.
pub trait PersonalNotifier: Notifier {
    fn send_to(
        &self,
        address: &str,
        message: &Message,
        settings: &Settings,
    ) -> Result<(), NotifyError>;

    /// Where the main channel sends every alert; `""` while it is off.
    fn main_address(&self, settings: &Settings) -> String;
}

/// Finds the chat the user wrote to the bot from.
pub trait ChatFinder: Send + Sync {
    fn find_chat_id(&self) -> Result<String, NotifyError>;
}
