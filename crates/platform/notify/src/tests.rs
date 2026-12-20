/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:24.154217
+ Revised: 	2026/12/20 01:11:43.712691
*/

//! The ports of `tests/adapters/notifiers/`: toasts, email, Telegram and the photos it uploads, against local
//! stand-ins only (a mail server with its own certificate, an HTTP server for the Bot API and picture hosts).

mod email;
mod email_server;
mod mail_server;
mod photos;
mod photos_errors;
mod telegram;
mod telegram_photos;
mod telegram_updates;
mod toast;
mod toast_safety;

use bounty_board_alerts::Message;
use bounty_board_http::testing::Reply;
use bounty_board_settings::SecretVault;
use bounty_board_settings::Settings;
use bounty_board_settings::testing::FakeVault;
use std::sync::Arc;

/// Python's `MSG`.
fn msg() -> Message {
    message(
        "Bounty Board: 2 updates",
        &["NEW: A", "SOON: B"],
        "full body",
        "https://x.test/?a=1&b=2",
    )
}

fn message(title: &str, headlines: &[&str], body: &str, link: &str) -> Message {
    Message {
        title: title.to_owned(),
        headlines: headlines.iter().map(|h| (*h).to_owned()).collect(),
        body: body.to_owned(),
        link: link.to_owned(),
        image: String::new(),
    }
}

/// A vault holding `secret` under `name`.
fn vault_with(name: &str, secret: &str) -> Arc<FakeVault> {
    let vault = Arc::new(FakeVault::default());
    vault.set(name, secret).expect("a secret saved");
    vault
}

/// A vault that fails every call, as a locked credential store.
fn locked_vault() -> Arc<FakeVault> {
    let vault = Arc::new(FakeVault::default());
    vault.fail.store(true, std::sync::atomic::Ordering::Relaxed);
    vault
}

fn email_settings() -> Settings {
    let mut s = Settings::default();
    s.email.enabled = true;
    s.email.sender = "me@x.test".to_owned();
    s.email.recipient = "you@x.test".to_owned();
    s
}

fn telegram_settings() -> Settings {
    let mut s = Settings::default();
    s.telegram.enabled = true;
    s.telegram.chat_id = "42".to_owned();
    s
}

/// A JSON answer.
fn json(status: u16, body: &serde_json::Value) -> Reply {
    Reply::json(status, body.to_string())
}
