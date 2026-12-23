/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:03.379739
+ Revised: 	2026/12/15 12:57:03.379739
*/

//! Where alerts go besides the Windows notifications: e-mail and Telegram (their secrets are in the vault).

use serde::{Deserialize, Serialize};

/// Alerts by e-mail.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmailSettings {
    pub enabled: bool,
    pub sender: String,
    pub recipient: String,
    pub smtp_host: String,
    pub smtp_port: i64,
}

impl Default for EmailSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            sender: String::new(),
            recipient: String::new(),
            smtp_host: "smtp.gmail.com".to_owned(),
            smtp_port: 465,
        }
    }
}

/// Alerts by Telegram.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TelegramSettings {
    pub enabled: bool,
    pub chat_id: String,
}
