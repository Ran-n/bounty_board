/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:15.701738
+ Revised: 	2026/12/15 20:57:15.508661
*/

//! Use case: send each player the alerts about their own events, at their own address (`Player::contacts`),
//! through the email account and Telegram bot set up in settings.
//!
//! A player's events are the tournaments they're marked as going to and the store events they're entered in on
//! TCG+ (as last read; not read yet counts as not entered); an automatic entry's result also goes to every player
//! it names. Each address gets its alerts as the main channels do (one message per batch, or one per alert on
//! Telegram): players sharing an address (a family's chat) get the alerts about any of their events once, and an
//! address that is also the main channel's, while that channel is on, gets nothing more (it already gets every
//! alert). Alerts about nobody's events (new events, products...) only go to the main channels.

use crate::alert::Alert;
use crate::batches::{Batch, BatchDelivery, Outlet, deliver};
use crate::dispatch::{DispatchError, Outgoing, PlayerDelivery};
use crate::log::Delivery;
use crate::notify::{Message, PersonalNotifier};
use bounty_board_core::fan_out::{Failure, Plan, fan_out_all};
use bounty_board_core::panics::panic_text;
use bounty_board_core::store::{StoreError, UnitOfWorkFactory};
use bounty_board_core::text;
use bounty_board_players::{Attendance, Contact, Player, Players};
use bounty_board_settings::Settings;
use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

const TARGET: &str = "bounty_board::player_alerts";

/// Between a channel and where a player's alert went ("email → #3"); the Alerts tab splits on it.
pub const DELIVERY_ARROW: &str = " → ";

/// Between the player IDs of one delivery ("email → #3, #4").
pub const RECIPIENT_SEPARATOR: &str = ", ";

/// Names the failed delivery when working out who gets an alert failed (a `channel.players` label).
pub const PLAYERS_CHANNEL: &str = "players";

/// Players' addresses sent to at once: they share the one mail account and Telegram bot, whose limits (Telegram:
/// about 30 messages a second across chats) a few at a time stays well under; Telegram's adapter waits out a 429.
pub const RECIPIENTS_AT_ONCE: usize = 4;

/// Whether a player is entered in a store event (the TCG+ entries).
pub trait EntryLookup: Send + Sync {
    /// `None` when not known (signed out, not read yet).
    fn entered(&self, player_id: i64, event_id: i64) -> Option<bool>;
}

/// Sends players the alerts about their own events.
pub struct PlayerAlerts<F> {
    uow: F,
    notifiers: BTreeMap<String, Arc<dyn PersonalNotifier>>,
    entries: Arc<dyn EntryLookup>,
}

/// The recipients found so far, by channel and address as [`same_key`] reads it, in the order first found.
struct Book<'a> {
    settings: &'a Settings,
    filed: Vec<((String, String), Recipient)>,
}

/// A player whose contacts are being filed, and the batch positions of the alerts about their events.
struct Owner<'a> {
    id: i64,
    indexes: &'a BTreeSet<usize>,
}

/// One address on one channel, and the players who get their alerts there (a family can share a chat).
struct Recipient {
    notifier: Arc<dyn PersonalNotifier>,
    address: String,
    players: Vec<i64>,
    /// Batch positions of the alerts about any of `players`' events.
    indexes: BTreeSet<usize>,
}

impl Recipient {
    fn send(&self, outgoing: &Outgoing<'_>) -> Vec<BatchDelivery> {
        let label = self.label();
        let send = |message: &Message| {
            self.notifier
                .send_to(&self.address, message, outgoing.settings)
        };
        let indexes: Vec<usize> = self.indexes.iter().copied().collect();
        let outlet = Outlet {
            send: &send,
            batching: self.notifier.batching(),
            label: &label,
        };
        let batch = Batch {
            alerts: outgoing.alerts,
            indexes: &indexes,
            compose: outgoing.compose,
        };
        deliver(&outlet, &batch)
    }

    /// Names the deliveries: the channel and the players' IDs. Never the address or a player's name: logs go
    /// into diagnostics and the Alerts log keeps this text.
    fn label(&self) -> String {
        let ids: Vec<String> = self.players.iter().map(|id| format!("#{id}")).collect();
        format!(
            "{}{DELIVERY_ARROW}{}",
            self.notifier.channel(),
            ids.join(RECIPIENT_SEPARATOR)
        )
    }
}

impl<F> PlayerAlerts<F>
where
    F: UnitOfWorkFactory,
    F::Work: Players + Attendance,
{
    /// `notifiers` by channel; a later one replaces an earlier one of the same channel.
    pub fn new(
        uow: F,
        notifiers: Vec<Arc<dyn PersonalNotifier>>,
        entries: Arc<dyn EntryLookup>,
    ) -> Self {
        let notifiers = notifiers
            .into_iter()
            .map(|n| (n.channel().to_owned(), n))
            .collect();
        Self {
            uow,
            notifiers,
            entries,
        }
    }

    fn notifier(&self, player: i64, channel: &str) -> Option<Arc<dyn PersonalNotifier>> {
        let found = self.notifiers.get(channel).cloned();
        if found.is_none() {
            tracing::warn!(
                target: TARGET,
                "player {player} has a {channel} contact but no {channel} channel is set up"
            );
        }
        found
    }

    /// The addresses to send to, each with the positions of the alerts it gets.
    fn recipients(
        &self,
        alerts: &[Alert],
        settings: &Settings,
    ) -> Result<Vec<Recipient>, StoreError> {
        let mut work = self.uow.begin()?;
        let players: Vec<Player> = work.players().all()?;
        let players: Vec<Player> = players
            .into_iter()
            .filter(|p| !p.contacts().is_empty())
            .collect();
        let going = if players.is_empty() {
            BTreeMap::new()
        } else {
            work.attendance().all()?
        };
        let mut book = Book {
            settings,
            filed: Vec::new(),
        };
        for player in &players {
            let Some(id) = player.id else {
                // never stored, so marked as going to nothing and entered in nothing: none of the alerts is theirs
                tracing::warn!(target: TARGET, "a player without an ID was skipped");
                continue;
            };
            let indexes: BTreeSet<usize> = (0..alerts.len())
                .filter(|i| self.concerns(id, &alerts[*i], &going))
                .collect();
            if indexes.is_empty() {
                continue;
            }
            let owner = Owner {
                id,
                indexes: &indexes,
            };
            for contact in player.contacts() {
                self.file(&mut book, &owner, contact);
            }
        }
        Ok(book
            .filed
            .into_iter()
            .map(|(_, recipient)| recipient)
            .collect())
    }

    /// Files one player's contact: a new recipient, or one more player at an address already filed. The main
    /// channel's own address and a contact without its channel are left out.
    fn file(&self, book: &mut Book<'_>, owner: &Owner<'_>, contact: Contact) {
        let id = owner.id;
        let Some(notifier) = self.notifier(id, contact.channel) else {
            return;
        };
        let channel = contact.channel;
        if same(&contact.address, &notifier.main_address(book.settings)) {
            tracing::info!(target: TARGET, "player {id}'s {channel} is the main one, which gets every alert");
            return;
        }
        let key = (channel.to_owned(), same_key(&contact.address));
        let at = book.filed.iter().position(|(known, _)| *known == key);
        let at = at.unwrap_or_else(|| {
            let fresh = Recipient {
                notifier,
                address: contact.address,
                players: Vec::new(),
                indexes: BTreeSet::new(),
            };
            book.filed.push((key, fresh));
            book.filed.len() - 1
        });
        let recipient = &mut book.filed[at].1;
        recipient.players.push(id);
        recipient.indexes.extend(owner.indexes.iter().copied());
    }

    /// The stored player `player_id`, read in a transaction of its own that is over before anything is sent (a
    /// mail server may take its time).
    fn player(&self, player_id: i64) -> Result<Player, DispatchError> {
        let mut work = self.uow.begin()?;
        let players = work.players().all()?;
        drop(work);
        players
            .into_iter()
            .find(|p| p.id == Some(player_id))
            .ok_or(DispatchError::UnknownPlayer(player_id))
    }

    /// Whether `alert` is about an event of player `id`.
    fn concerns(&self, id: i64, alert: &Alert, going: &BTreeMap<i64, BTreeSet<i64>>) -> bool {
        if alert
            .regional_id
            .and_then(|regional| going.get(&regional))
            .is_some_and(|players| players.contains(&id))
        {
            return true;
        }
        if alert.player_ids.contains(&id) {
            return true; // armed for the event: how their automatic entry went
        }
        alert
            .store_event_id
            .is_some_and(|event| self.entries.entered(id, event) == Some(true))
    }
}

impl<F> PlayerDelivery for PlayerAlerts<F>
where
    F: UnitOfWorkFactory,
    F::Work: Players + Attendance,
{
    fn send(&self, outgoing: &Outgoing<'_>) -> Vec<BatchDelivery> {
        let alerts = outgoing.alerts;
        let looked_up = catch_unwind(AssertUnwindSafe(|| {
            self.recipients(alerts, outgoing.settings)
        }));
        let why = match looked_up {
            Ok(Ok(recipients)) => return send_each(recipients, outgoing),
            Ok(Err(error)) => error.to_string(),
            Err(bug) => panic_text(bug.as_ref()).to_owned(),
        };
        // the store lookups: a failed delivery, so the main channels' deliveries are still recorded
        tracing::error!(
            target: TARGET,
            "working out which players get these {} alert(s) failed: {why}",
            alerts.len()
        );
        vec![BatchDelivery {
            indexes: (0..alerts.len()).collect(),
            delivery: Delivery::failed(PLAYERS_CHANNEL, bounty_board_i18n::t("failure.bug")),
        }]
    }

    /// Delivers the alerts (a test) to every contact of one player, the main ones included: it checks their
    /// address works. Nothing when they have no contact.
    fn send_test(
        &self,
        player_id: i64,
        outgoing: &Outgoing<'_>,
    ) -> Result<Vec<BatchDelivery>, DispatchError> {
        let player = self.player(player_id)?;
        let mut sent = Vec::new();
        for contact in player.contacts() {
            let Some(notifier) = self.notifier(player_id, contact.channel) else {
                continue;
            };
            let recipient = Recipient {
                notifier,
                address: contact.address,
                players: vec![player_id],
                indexes: (0..outgoing.alerts.len()).collect(),
            };
            sent.extend(recipient.send(outgoing));
        }
        tracing::info!(
            target: TARGET,
            "test sent to player {player_id} on {} channel(s)",
            sent.len()
        );
        Ok(sent)
    }
}

/// Sends every recipient its alerts, a few at once; a recipient whose sending failed with a bug is a failed
/// delivery of its own alerts, and the others are kept.
fn send_each(recipients: Vec<Recipient>, outgoing: &Outgoing<'_>) -> Vec<BatchDelivery> {
    let work = |r: &Recipient| -> Result<Vec<BatchDelivery>, Infallible> { Ok(r.send(outgoing)) };
    let plan = Plan::new(RECIPIENTS_AT_ONCE, "player-alert");
    let mut sent = Vec::new();
    for outcome in fan_out_all(recipients, work, &plan) {
        match outcome.result {
            Ok(deliveries) => sent.extend(deliveries),
            Err(failure) => {
                let label = outcome.item.label();
                let why = match failure {
                    Failure::Bug(text) => text,
                    Failure::Error(never) => match never {},
                };
                tracing::error!(target: TARGET, "{label} delivery failed: {why}");
                sent.push(BatchDelivery {
                    indexes: outcome.item.indexes.iter().copied().collect(),
                    delivery: Delivery::failed(label, bounty_board_i18n::t("failure.bug")),
                });
            }
        }
    }
    sent
}

/// Addresses that reach the same inbox or chat: email is case-insensitive, chat IDs are digits.
fn same_key(address: &str) -> String {
    text::casefold(text::strip(address))
}

fn same(address: &str, other: &str) -> bool {
    !other.is_empty() && same_key(address) == same_key(other)
}
