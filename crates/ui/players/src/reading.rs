/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:34.852499
+ Revised: 	2026/12/20 15:43:35.735576
*/

//! Reading the players, who is signed in to TCG+ and the rules, and putting them on the cards.

use crate::{TARGET, card::Card, failure::Failure, services::PlayersData, tab::PlayersTab};
use bounty_board_core::failures::{Source, failure_text};
use bounty_board_entries::{AutoEntryRule, EntryError, TcgPlusAccount};
use bounty_board_players::Player;
use bounty_board_ui_shared::tab::Tab;
use gpui::Context;
use std::collections::BTreeMap;

/// What one read brought.
pub(crate) struct Read {
    /// How much this tab had stored when it was asked for.
    asked: u64,
    players: Vec<Player>,
    /// The error when the sessions could not be read: the players are then shown as signed out.
    accounts: Result<BTreeMap<i64, TcgPlusAccount>, EntryError>,
    rules: Vec<AutoEntryRule>,
    stores: BTreeMap<i64, String>,
}

pub(crate) fn read(data: &dyn PlayersData, asked: u64) -> Result<Read, Failure> {
    let players = data.players()?;
    let (rules, stores) = (data.rules()?, data.stores()?);
    let accounts = match data.accounts() {
        Err(error @ EntryError::Vault(_)) => {
            tracing::error!(target: TARGET, "TCG+ sessions unreadable: {error}");
            Err(error)
        }
        other => Ok(other?),
    };
    Ok(Read {
        asked,
        players,
        accounts,
        rules,
        stores,
    })
}

impl PlayersTab {
    pub(crate) fn show(&mut self, read: Read, cx: &mut Context<Self>) {
        if read.asked != self.stored {
            self.refresh(cx);
            return;
        }
        self.accounts = match read.accounts {
            Ok(accounts) => {
                self.vault.succeeded();
                accounts
            }
            Err(error) => {
                let words = failure_text(error.cause(), Source::TcgPlus);
                self.vault.failed(words, cx);
                BTreeMap::new()
            }
        };
        (self.rules, self.stores) = (read.rules, read.stores);
        self.show_players(read.players, cx);
        self.loaded = true;
        cx.notify();
    }

    /// A card for each of `players`: the one there is, with what is typed on it, or a new one.
    fn show_players(&mut self, players: Vec<Player>, cx: &mut Context<Self>) {
        let order = |cards: &[Card]| -> Vec<i64> { cards.iter().map(|card| card.id).collect() };
        let before = order(&self.cards);
        let cards = std::mem::take(&mut self.cards).into_iter();
        let mut kept: BTreeMap<i64, Card> = cards.map(|card| (card.id, card)).collect();
        for player in players {
            let Some(id) = player.id else {
                tracing::error!(target: TARGET, "a stored player has no ID and can't be shown");
                continue;
            };
            if let Some(mut card) = kept.remove(&id) {
                card.show(player, cx);
                self.cards.push(card);
            } else {
                self.cards.extend(self.new_card(id, player, cx));
            }
        }
        if order(&self.cards) != before {
            self.lay_out_again();
        }
    }

    /// `None` (logged) when the window is gone.
    fn new_card(&self, id: i64, player: Player, cx: &mut Context<Self>) -> Option<Card> {
        let tab = cx.weak_entity();
        let made = self.window.update(cx, |_, window, cx| {
            Card::new((id, player), &tab, window, cx)
        });
        let gone = |error: &_| tracing::info!(target: TARGET, "no card for player {id}: {error:#}");
        made.inspect_err(gone).ok()
    }
}
