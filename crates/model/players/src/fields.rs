/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:21.262647
+ Revised: 	2026/12/15 20:24:21.262647
*/

//! A player's fields by name: which text fields can be edited, which are on/off switches, and each one's value,
//! so a field typed in the window is checked and saved by its name.

use crate::player::Player;

/// The on/off fields: whether a player gets their own alerts on each channel.
pub const ALERT_SWITCHES: [&str; 2] = ["email_alerts", "telegram_alerts"];

/// The text fields [`crate::SavedPlayers::set_field`] can save: not the id, the derived `phone_country_code` or
/// the switches. In the order of [`Player`]'s fields.
pub const EDITABLE_FIELDS: [&str; 11] = [
    "first_name",
    "last_name",
    "bandai_id",
    "username",
    "email",
    "phone_country",
    "phone",
    "country",
    "birth_date",
    "alert_email",
    "telegram_chat_id",
];

impl Player {
    /// The text field called `name` (one of [`EDITABLE_FIELDS`]); `None` for any other name.
    pub fn text_field(&self, name: &str) -> Option<&str> {
        let value = match name {
            "first_name" => &self.first_name,
            "last_name" => &self.last_name,
            "bandai_id" => &self.bandai_id,
            "username" => &self.username,
            "email" => &self.email,
            "phone_country" => &self.phone_country,
            "phone" => &self.phone,
            "country" => &self.country,
            "birth_date" => &self.birth_date,
            "alert_email" => &self.alert_email,
            "telegram_chat_id" => &self.telegram_chat_id,
            _ => return None,
        };
        Some(value)
    }

    /// The text field called `name`, to change it; `None` for a name that isn't one of [`EDITABLE_FIELDS`].
    pub fn text_field_mut(&mut self, name: &str) -> Option<&mut String> {
        let value = match name {
            "first_name" => &mut self.first_name,
            "last_name" => &mut self.last_name,
            "bandai_id" => &mut self.bandai_id,
            "username" => &mut self.username,
            "email" => &mut self.email,
            "phone_country" => &mut self.phone_country,
            "phone" => &mut self.phone,
            "country" => &mut self.country,
            "birth_date" => &mut self.birth_date,
            "alert_email" => &mut self.alert_email,
            "telegram_chat_id" => &mut self.telegram_chat_id,
            _ => return None,
        };
        Some(value)
    }

    /// The on/off field called `name` (one of [`ALERT_SWITCHES`]), to change it; `None` for any other name.
    pub fn switch_mut(&mut self, name: &str) -> Option<&mut bool> {
        match name {
            "email_alerts" => Some(&mut self.email_alerts),
            "telegram_alerts" => Some(&mut self.telegram_alerts),
            _ => None,
        }
    }
}
