#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 19:06:20.397866
Revised: 2026/11/21 18:34:23.526905

Use case: send each player the alerts about their own events, at their own
address (``Player.contacts``), through the email account and Telegram bot set
up in settings.

A player's events are the tournaments they're marked as going to and the store
events they're entered in on TCG+ (as last read; not read yet counts as not
entered); an automatic entry's result also goes to every player it names.
Each address gets its alerts as the main channels do (one message
per batch, or one per alert on Telegram): players sharing an address (a
family's chat) get the alerts about any of their events once, and an address
that is also the main
channel's, while that channel is on, gets nothing more (it already gets every
alert). Alerts about nobody's events (new events, products...) only go to the
main channels.
"""

import logging
from collections.abc import Sequence
from dataclasses import dataclass, field
from functools import partial
from typing import Protocol

from bounty_board.application.batches import BatchDelivery, Compose, deliver
from bounty_board.application.fan_out import fan_out
from bounty_board.application.ports.notify import PersonalNotifier
from bounty_board.application.ports.store import Delivery, UnitOfWorkFactory
from bounty_board.domain.alerts import Alert
from bounty_board.domain.players import Player
from bounty_board.domain.preferences import Settings
from bounty_board.i18n import t

logger = logging.getLogger("bounty_board.application.player_alerts")

DELIVERY_ARROW = " → "
"""Between a channel and where a player's alert went ("email → #3"); the Alerts tab splits on it (``channel_label``)."""

RECIPIENT_SEPARATOR = ", "
"""Between the player IDs of one delivery ("email → #3, #4")."""

PLAYERS_CHANNEL = "players"
"""Names the failed delivery when working out who gets an alert failed (a ``channel.players`` label)."""

RECIPIENTS_AT_ONCE = 4
"""Players' addresses sent to at once: they share the one mail account and Telegram bot, whose limits (Telegram:
about 30 messages a second across chats) a few at a time stays well under; Telegram's adapter waits out a 429."""


class EntryLookup(Protocol):
    def entered(self, player_id: int, event_id: int) -> bool | None:
        """Whether the player is entered in the store event (``StoreEntries``); ``None`` when not known."""
        ...


class PlayerAlerts:
    def __init__(self, uow: UnitOfWorkFactory, notifiers: Sequence[PersonalNotifier], entries: EntryLookup) -> None:
        self._uow = uow
        self._notifiers = {n.channel: n for n in notifiers}
        self._entries = entries

    def send(self, alerts: Sequence[Alert], compose: Compose, settings: Settings) -> list[BatchDelivery]:
        """Deliver to every player with a contact the alerts of ``alerts`` about their events, made into
        messages by ``compose``."""
        try:
            recipients = self._recipients(alerts, settings)
        except Exception:  # the store lookups: a failed delivery, so the main channels' deliveries are still recorded
            logger.exception("working out which players get these %d alert(s) failed", len(alerts))
            return [BatchDelivery(tuple(range(len(alerts))), Delivery(PLAYERS_CHANNEL, False, t("failure.bug")))]
        sends = fan_out(recipients, lambda r: r.send(alerts, compose, settings), RECIPIENTS_AT_ONCE, "player-alert")
        sent: list[BatchDelivery] = []
        for outcome in sends:
            if outcome.error is None:
                sent += outcome.result()
                continue
            recipient = outcome.item
            logger.error("%s delivery failed", recipient.label, exc_info=outcome.error)
            sent.append(
                BatchDelivery(tuple(sorted(recipient.indexes)), Delivery(recipient.label, False, t("failure.bug")))
            )
        return sent

    def _recipients(self, alerts: Sequence[Alert], settings: Settings) -> list["_Recipient"]:
        """The addresses to send to, each with the positions of the alerts it gets."""
        with self._uow() as uow:
            players = [p for p in uow.players.all() if p.contacts]
            going = uow.attendance.all() if players else {}
        recipients: dict[tuple[str, str], _Recipient] = {}
        for player in players:
            indexes = {i for i, a in enumerate(alerts) if self._concerns(player, a, going)}
            if not indexes:
                continue
            for channel, address in player.contacts.items():
                notifier = self._notifiers.get(channel)
                if notifier is None:
                    logger.warning(
                        "player %d has a %s contact but no %s channel is set up", player.id, channel, channel
                    )
                    continue
                if _same(address, notifier.main_address(settings)):
                    logger.info("player %d's %s is the main one, which gets every alert", player.id, channel)
                    continue
                recipient = recipients.setdefault((channel, _same_key(address)), _Recipient(notifier, address))
                recipient.players.append(player)
                recipient.indexes |= indexes
        return list(recipients.values())

    def send_test(
        self, player_id: int, alerts: Sequence[Alert], compose: Compose, settings: Settings
    ) -> list[BatchDelivery]:
        """Deliver ``alerts`` (a test) to every contact of one player, the main ones included: it checks their
        address works. Nothing when they have no contact."""
        with self._uow() as uow:
            player = next((p for p in uow.players.all() if p.id == player_id), None)
        if player is None:
            raise KeyError(f"no player {player_id}")
        sent: list[BatchDelivery] = []
        for channel, address in player.contacts.items():
            notifier = self._notifiers.get(channel)
            if notifier is None:
                logger.warning("player %d has a %s contact but no %s channel is set up", player.id, channel, channel)
                continue
            recipient = _Recipient(notifier, address, [player], set(range(len(alerts))))
            sent += recipient.send(alerts, compose, settings)
        logger.info("test sent to player %d on %d channel(s)", player_id, len(sent))
        return sent

    def _concerns(self, player: Player, alert: Alert, going: dict[int, frozenset[int]]) -> bool:
        if alert.regional_id is not None and player.id in going.get(alert.regional_id, frozenset()):
            return True
        if player.id in alert.player_ids:  # armed for the event: how their automatic entry went
            return True
        return (
            alert.store_event_id is not None
            and player.id is not None
            and self._entries.entered(player.id, alert.store_event_id) is True
        )


@dataclass(slots=True)
class _Recipient:
    """One address on one channel, and the players who get their alerts there (a family can share a chat)."""

    notifier: PersonalNotifier
    address: str
    players: list[Player] = field(default_factory=list)
    indexes: set[int] = field(default_factory=set)
    """Batch positions of the alerts about any of ``players``' events."""

    def send(self, alerts: Sequence[Alert], compose: Compose, settings: Settings) -> list[BatchDelivery]:
        send = partial(self.notifier.send_to, self.address, settings=settings)
        return deliver(send, self.notifier.per_alert, alerts, sorted(self.indexes), compose, self.label)

    @property
    def label(self) -> str:
        """Names the deliveries: the channel and the players' IDs. Never the address or a player's name: logs go
        into diagnostics and the Alerts log keeps this text."""
        return f"{self.notifier.channel}{DELIVERY_ARROW}" + RECIPIENT_SEPARATOR.join(f"#{p.id}" for p in self.players)


def _same_key(address: str) -> str:
    """Addresses that reach the same inbox or chat: email is case-insensitive, chat IDs are digits."""
    return address.strip().casefold()


def _same(address: str, other: str) -> bool:
    return bool(other) and _same_key(address) == _same_key(other)
