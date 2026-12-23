/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:22.443308
+ Revised: 	2026/12/15 20:24:22.443308
*/

//! The alert channels: Telegram (with photos), e-mail over SMTP (`lettre`) and Windows toasts (WinRT), the
//! Python app's `adapters/notifiers/`.
//!
//! - [`toast`]: [`ToastNotifier`], a Windows notification that opens the link when clicked.
//! - [`email`]: [`EmailNotifier`], mail through the SMTP account in settings (implicit TLS, the server's
//!   certificate and name checked), over a [`MailServer`] ([`email::smtp`]).
//! - [`telegram`]: [`TelegramNotifier`], one message per alert through the Bot API, a picture as a photo; it also
//!   finds the chat the user wrote to the bot from.
//! - [`photos`]: [`SavedPhotos`], pictures as Telegram takes them (JPEG, from the app's saved copies).
//!
//! Errors reach the screen as translated words without an address or a server's text; the details go to the log,
//! which never carries an address, a bot token or a player's name either (logs go into diagnostics).

pub mod email;
pub mod photos;
pub mod telegram;
pub mod toast;

pub use email::{EmailNotifier, MailServer};
pub use photos::{PhotoSource, SavedPhotos};
pub use telegram::TelegramNotifier;
pub use toast::{ToastNotifier, ToastShower, toast_xml};

#[cfg(test)]
mod tests;
