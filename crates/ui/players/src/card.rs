/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:34.452704
+ Revised: 	2026/12/20 16:18:43.046342
*/

//! One player's card: the player as last stored, the text being typed in each field, and what is under way on it.

use crate::{
    failure::{Failure, words},
    tab::PlayersTab,
};
use bounty_board_alerts::{
    DispatchResult,
    delivery_words::{PlayerNames, test_result},
};
use bounty_board_entries::EntryError;
use bounty_board_i18n::t;
use bounty_board_players::{FIELD_ROWS, Player};
use bounty_board_ui_shared::{
    background::JobError,
    fields::{SavingField, TextInput, Wording},
    telegram_chat::ChatDetector,
};
use gpui::{App, AppContext, Entity, WeakEntity, Window};
use std::collections::BTreeMap;

/// The address for the alerts and the chat, which stand beside their switches and not with the other fields.
pub(crate) const ADDRESS: &str = "alert_email";
pub(crate) const CHAT: &str = "telegram_chat_id";

/// A card's own state. It stays for as long as the player does: what is typed, open or under way on it is kept while
/// the others change.
pub(crate) struct Card {
    pub(crate) id: i64,
    pub(crate) player: Player,
    fields: BTreeMap<&'static str, Entity<SavingField>>,
    pub(crate) phone_country: PickedCountry,
    pub(crate) alerts: Alerts,
    pub(crate) account: Account,
}

/// The phone's country as picked, until it is stored.
#[derive(Default)]
pub(crate) struct PickedCountry {
    /// Its code; none once what was picked is what is stored.
    pub(crate) picked: Option<String>,
    pub(crate) saving: bool,
    pub(crate) problem: Option<Wording>,
}

/// What is under way in the row of the player's own alerts.
pub(crate) struct Alerts {
    pub(crate) detector: Entity<ChatDetector>,
    /// The switches being saved, as they were set.
    pub(crate) switching: BTreeMap<&'static str, bool>,
    pub(crate) test: Test,
}

impl Alerts {
    /// What was wrong with the last test may be mended now.
    pub(crate) fn forget_problem(&mut self) {
        if self.test.problem().is_some() {
            self.test = Test::Quiet;
        }
    }
}

/// How the last test alert went; one that arrived is told as a message.
pub(crate) enum Test {
    Quiet,
    Sending,
    /// Nowhere to send it, or a channel refused it.
    NotSent(DispatchResult, PlayerNames),
    Failed(JobError<Failure>),
}

impl Test {
    /// Why the test didn't arrive, in words.
    pub(crate) fn problem(&self) -> Option<String> {
        match self {
            Self::Quiet | Self::Sending => None,
            Self::NotSent(result, names) => {
                test_result(result, &t("players.test_nowhere"), names).err()
            }
            Self::Failed(error) => Some(words(error)),
        }
    }
}

/// What is under way with the player's TCG+ account.
#[derive(Default)]
pub(crate) struct Account {
    /// The token field, while it is open.
    pub(crate) token: Option<Token>,
    /// Why the last sign-in through the window failed, until the next try, in the window or with a token.
    pub(crate) problem: Option<JobError<EntryError>>,
    pub(crate) signing_out: bool,
}

/// An open token field.
pub(crate) struct Token {
    pub(crate) input: Entity<TextInput>,
    /// The token TCG+ turned down or is being asked about: it isn't sent twice.
    pub(crate) asked: String,
    pub(crate) checking: bool,
    pub(crate) problem: Option<JobError<EntryError>>,
}

/// What the field called `name` shows of `player`.
pub(crate) fn shown<'a>(player: &'a Player, name: &str) -> &'a str {
    if name == ADDRESS {
        player.alert_address()
    } else {
        player.text_field(name).unwrap_or_default()
    }
}

/// The name of a part of the card of the player `id`: `player-3-first-name`.
pub(crate) fn part(id: i64, name: &str) -> String {
    format!("player-{id}-{}", name.replace('_', "-"))
}

impl Card {
    /// The card of `player`, stored under `id`, on `tab`.
    pub(crate) fn new(
        (id, player): (i64, Player),
        tab: &WeakEntity<PlayersTab>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let names = FIELD_ROWS.into_iter().flatten().chain([ADDRESS, CHAT]);
        let fields = names.map(|name| {
            let value = shown(&player, name);
            let input = cx.new(|cx| TextInput::new(part(id, name), value, window, cx));
            let save = PlayersTab::saver(tab.clone(), id, name);
            (name, cx.new(|cx| SavingField::new(input, save, cx)))
        });
        let fields = fields.collect();
        Self {
            id,
            fields,
            player,
            phone_country: PickedCountry::default(),
            alerts: Alerts {
                detector: cx.new(|_| ChatDetector::default()),
                switching: BTreeMap::new(),
                test: Test::Quiet,
            },
            account: Account::default(),
        }
    }

    /// The field called `name`: one of [`FIELD_ROWS`], [`ADDRESS`] or [`CHAT`].
    pub(crate) fn field(&self, name: &str) -> Option<&Entity<SavingField>> {
        self.fields.get(name)
    }

    /// The player was read again: show it, but for what is being typed.
    pub(crate) fn show(&mut self, player: Player, cx: &mut App) {
        self.player = player;
        for name in self.fields.keys() {
            self.show_field(name, cx);
        }
    }

    /// Show what is stored in the field called `name`, unless it is being typed over.
    pub(crate) fn show_field(&self, name: &str, cx: &mut App) {
        if let Some(field) = self.field(name) {
            let stored = shown(&self.player, name);
            field.update(cx, |field, cx| field.saved_elsewhere(stored, cx));
        }
    }

    /// The code of the phone's country: the one picked just now, or the stored one.
    pub(crate) fn phone_country_code(&self) -> &str {
        let picked = self.phone_country.picked.as_deref();
        picked.unwrap_or(&self.player.phone_country)
    }

    /// Whether the switch called `name` is on, as it was set just now or is stored.
    pub(crate) fn is_on(&self, name: &str) -> bool {
        let stored = if name == "email_alerts" {
            self.player.email_alerts
        } else {
            self.player.telegram_alerts
        };
        self.alerts.switching.get(name).copied().unwrap_or(stored)
    }
}
