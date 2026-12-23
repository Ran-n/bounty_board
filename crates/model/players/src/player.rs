/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:21.522387
+ Revised: 	2026/12/15 20:24:21.522387
*/

//! Players whose details get typed into tournament registration forms.
//!
//! Saved so each field can be copied with one click while registering, plus where each player wants the alerts
//! about their own events. Pure data, no I/O.

use crate::fields::EDITABLE_FIELDS;
use bounty_board_core::text;
use bounty_board_events::phone_countries::phone_country;
use bounty_board_i18n::Translator;

/// Copyable fields, in the order registration forms usually ask for them. `phone_country_code` is derived from
/// `phone_country`, the field actually saved.
pub const PLAYER_FIELDS: [&str; 9] = [
    "first_name",
    "last_name",
    "bandai_id",
    "username",
    "email",
    "phone_country_code",
    "phone",
    "country",
    "birth_date",
];

/// Display name of a player field in `translator`'s language.
pub fn player_field_label(translator: &Translator, name: &str) -> String {
    translator.t(&format!("player.field.{name}"), &[])
}

/// One place a player gets their own alerts: the notifier channel (`email`, `telegram`) and the address there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contact {
    pub channel: &'static str,
    pub address: String,
}

/// A player with no stored id was asked for it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("player '{0}' has no stored id yet")]
pub struct UnsavedPlayer(pub String);

/// One saved player.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Player {
    /// `None` until saved.
    pub id: Option<i64>,
    pub first_name: String,
    pub last_name: String,
    pub bandai_id: String,
    pub username: String,
    pub email: String,
    /// ISO code of the phone's country (e.g. ES), or empty.
    pub phone_country: String,
    pub phone: String,
    /// Country name as listed in `PHONE_COUNTRIES` (what registration forms ask for), or empty.
    pub country: String,
    /// ISO date (YYYY-MM-DD) or empty.
    pub birth_date: String,
    /// Email this player the alerts about their own events.
    pub email_alerts: bool,
    /// Where their alerts go; empty = `email`.
    pub alert_email: String,
    /// Telegram chat their alerts go to (through the app's bot), kept while `telegram_alerts` is off.
    pub telegram_chat_id: String,
    /// Send this player the alerts about their own events on Telegram.
    pub telegram_alerts: bool,
}

impl Player {
    /// Where their alert emails go: `alert_email`, else their own `email`.
    pub fn alert_address(&self) -> &str {
        if self.alert_email.is_empty() {
            &self.email
        } else {
            &self.alert_email
        }
    }

    /// Where this player gets the alerts about their own events, per notifier channel: email first, then
    /// Telegram, each only while switched on and known.
    pub fn contacts(&self) -> Vec<Contact> {
        let email = if self.email_alerts {
            self.alert_address()
        } else {
            ""
        };
        let telegram = if self.telegram_alerts {
            self.telegram_chat_id.as_str()
        } else {
            ""
        };
        [("email", email), ("telegram", telegram)]
            .into_iter()
            .filter(|(_, address)| !address.is_empty())
            .map(|(channel, address)| Contact {
                channel,
                address: address.to_owned(),
            })
            .collect()
    }

    /// The name shown for the player in `translator`'s language: their full name, else their username, else
    /// "Unnamed player".
    pub fn display_name_in(&self, translator: &Translator) -> String {
        let full = self.full_name();
        if !full.is_empty() {
            full
        } else if !self.username.is_empty() {
            self.username.clone()
        } else {
            translator.t("player.unnamed", &[])
        }
    }

    /// [`Player::display_name_in`] in the language in use.
    pub fn display_name(&self) -> String {
        self.display_name_in(bounty_board_i18n::shared())
    }

    pub fn full_name(&self) -> String {
        [self.first_name.as_str(), self.last_name.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The id the store gave the player. Only a player not yet saved has none, and nothing that reads a saved
    /// player (a card, a save, a delete) can be given one: that is an error here, not passed on as `None`.
    pub fn stored_id(&self) -> Result<i64, UnsavedPlayer> {
        self.id.ok_or_else(|| UnsavedPlayer(self.display_name()))
    }

    /// What the player goes by in who's going: their username, else their name.
    pub fn handle(&self) -> String {
        if self.username.is_empty() {
            self.display_name()
        } else {
            self.username.clone()
        }
    }

    /// Dialling code of the phone's country (e.g. +34); empty when no country is picked.
    pub fn phone_country_code(&self) -> String {
        phone_country(&self.phone_country).map_or_else(String::new, |country| country.dial_code())
    }

    /// The phone with its dialling code in front, when both are known.
    pub fn full_phone(&self) -> String {
        if self.phone.is_empty() {
            return String::new();
        }
        let code = self.phone_country_code();
        [code.as_str(), self.phone.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Same player with every text field stripped of surrounding spaces and the phone country upper case.
    pub fn cleaned(&self) -> Self {
        let mut cleaned = self.clone();
        for name in EDITABLE_FIELDS {
            if let Some(field) = cleaned.text_field_mut(name) {
                *field = text::strip(field).to_owned();
            }
        }
        cleaned.phone_country = cleaned.phone_country.to_uppercase();
        cleaned
    }
}
