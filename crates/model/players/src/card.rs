/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:48:31.971265
+ Revised: 	2026/12/20 15:21:37.130939
*/

//! What a player's card in the Players tab says, decided without drawing it: who it is about (Python's `initials` and
//! `identity_line`), which fields it has and how many stand side by side, and where the alerts about the player's own
//! events go (the rules of its `AlertsRow`).

use crate::player::Player;
use bounty_board_core::text::{casefold, strip};
use bounty_board_i18n::Translator;

/// The card's two rows of fields: who the player is at a tournament (names, then the two handles), then how to reach
/// them and their personal details. The dialling code has no field: it comes from the phone's country.
pub const FIELD_ROWS: [[&str; 4]; 2] = [
    ["first_name", "last_name", "username", "bandai_id"],
    ["email", "phone", "country", "birth_date"],
];

/// The least width of a window with room for a whole row of fields, and the header's two halves side by side; and
/// the least with room for two fields (Flet's `md` and `sm`).
const WIDE: f32 = 768.0;
const NARROW: f32 = 576.0;

/// How the card is laid out in a window of some width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardWidth {
    /// Four fields side by side, two halves.
    Wide,
    /// Two fields side by side, the halves one under the other.
    Narrow,
    /// Everything one under the other.
    Least,
}

impl CardWidth {
    /// In a window `width` wide.
    pub fn in_window(width: f32) -> Self {
        if width >= WIDE {
            Self::Wide
        } else if width >= NARROW {
            Self::Narrow
        } else {
            Self::Least
        }
    }

    /// How many fields stand side by side.
    pub fn fields(self) -> usize {
        match self {
            Self::Wide => 4,
            Self::Narrow => 2,
            Self::Least => 1,
        }
    }

    /// Whether what comes in halves (the header, the two alert channels) stands side by side.
    pub fn halves(self) -> bool {
        self == Self::Wide
    }
}

/// The catalog key of what is shown in an empty field; `None` for one whose label says enough.
pub fn field_hint(name: &str) -> Option<&'static str> {
    Some(match name {
        "birth_date" => "players.hint.birth_date",
        "bandai_id" => "players.hint.bandai_id",
        "phone" => "players.hint.phone",
        "country" => "players.pick_from_list",
        "alert_email" => "players.hint.alert_email",
        "telegram_chat_id" => "players.hint.telegram_chat_id",
        _ => return None,
    })
}

/// Whether `typed` is the address `own`, whatever the case and the spaces around it; never when there is no `own`.
pub fn same_email(typed: &str, own: &str) -> bool {
    !own.is_empty() && casefold(strip(typed)) == casefold(strip(own))
}

fn first_letter(text: &str) -> Option<char> {
    text.chars().find(|letter| letter.is_alphabetic())
}

impl Player {
    /// The first letters of the player's first and last names, else of their username; empty when there are none.
    pub fn initials(&self) -> String {
        let names = [&self.first_name, &self.last_name];
        let names: String = names
            .into_iter()
            .filter_map(|name| first_letter(name))
            .collect();
        let letters = if names.is_empty() {
            first_letter(&self.username).map_or_else(String::new, String::from)
        } else {
            names
        };
        letters.to_uppercase()
    }

    /// The line under the name: username and player ID, whichever are filled; `None` when neither is.
    pub fn identity_line(&self) -> Option<String> {
        self.identity_line_in(bounty_board_i18n::shared())
    }

    /// [`identity_line`](Self::identity_line) in `translator`'s language.
    pub fn identity_line_in(&self, translator: &Translator) -> Option<String> {
        let id = match self.bandai_id.as_str() {
            "" => String::new(),
            id => translator.t("players.player_id_short", &[("id", &id)]),
        };
        let parts = [self.username.clone(), id];
        let parts: Vec<String> = parts.into_iter().filter(|part| !part.is_empty()).collect();
        (!parts.is_empty()).then(|| parts.join(" · "))
    }

    /// What is saved when `typed` is the address for the alerts: nothing when it is the player's own email, which the
    /// alerts then follow.
    pub fn alert_email_to_save(&self, typed: &str) -> String {
        if same_email(typed, &self.email) {
            String::new()
        } else {
            typed.to_owned()
        }
    }

    /// Whether the player gets the alerts about their own events anywhere, as far as the switches say.
    pub fn alerts_on(&self) -> bool {
        self.email_alerts || self.telegram_alerts
    }

    /// The catalog keys naming each channel that is switched on with nowhere to send.
    pub fn alerts_missing(&self) -> Vec<&'static str> {
        let email = (self.email_alerts, self.alert_address());
        let telegram = (self.telegram_alerts, self.telegram_chat_id.as_str());
        let channels = [
            (email, "players.no_alert_email"),
            (telegram, "players.no_chat_id"),
        ];
        channels
            .into_iter()
            .filter(|((on, address), _)| *on && address.is_empty())
            .map(|(_, key)| key)
            .collect()
    }

    /// Takes over the field or switch called `name` from `saved`, the player as stored once it was: the other fields
    /// keep their own newest value, as two saves may answer in another order than they were made.
    pub fn adopt(&mut self, saved: &Self, name: &str) {
        match name {
            "email_alerts" => self.email_alerts = saved.email_alerts,
            "telegram_alerts" => self.telegram_alerts = saved.telegram_alerts,
            _ => {
                if let (Some(field), Some(value)) =
                    (self.text_field_mut(name), saved.text_field(name))
                {
                    value.clone_into(field);
                }
            }
        }
    }
}
