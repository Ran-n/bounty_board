#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:03.681665
Revised: 2026/11/02 08:41:00.659926

Use case: the players whose details are copied into registration forms,
and which tournaments each of them is going to (got a ticket for).
"""

import logging
from dataclasses import replace

from bounty_board.application.clock import Clock, local_date
from bounty_board.application.ports.store import UnitOfWorkFactory
from bounty_board.domain.players import ALERT_SWITCHES, EDITABLE_FIELDS, Player, field_error

logger = logging.getLogger("bounty_board.application.players")


class InvalidPlayerField(ValueError):
    """A typed value can't be saved in that field."""


class Players:
    def __init__(self, uow: UnitOfWorkFactory, clock: Clock) -> None:
        self._uow = uow
        self._clock = clock

    def all(self) -> list[Player]:
        with self._uow() as uow:
            return uow.players.all()

    def add(self) -> Player:
        """A new, empty player to fill in place."""
        with self._uow() as uow:
            player = uow.players.save(Player())
        logger.info("player %d added", player.id)
        return player

    def set_field(self, player_id: int, name: str, value: str) -> Player:
        """Save one text field (``EDITABLE_FIELDS``). Raises ``InvalidPlayerField`` (nothing saved) when the value
        doesn't fit, ``ValueError`` for a name that isn't an editable text field."""
        if name not in EDITABLE_FIELDS:
            logger.warning("player %d: %s is not an editable text field", player_id, name)
            raise ValueError(f"{name} is not an editable text player field")
        error = field_error(name, value, local_date(self._clock()))
        if error is not None:
            raise InvalidPlayerField(error)
        saved = self._change(player_id, name, value)
        logger.info("player %d: %s saved", player_id, name)  # never log the value itself: it's personal data
        return saved

    def set_switch(self, player_id: int, name: str, on: bool) -> Player:
        """Save one on/off field (``ALERT_SWITCHES``); raises ``ValueError`` for any other field."""
        if name not in ALERT_SWITCHES:
            logger.warning("player %d: %s is not an on/off field", player_id, name)
            raise ValueError(f"{name} is not an on/off player field")
        saved = self._change(player_id, name, on)
        logger.info("player %d: %s %s", player_id, name, "on" if on else "off")
        return saved

    def _change(self, player_id: int, name: str, value: str | bool) -> Player:
        with self._uow() as uow:
            current = next((p for p in uow.players.all() if p.id == player_id), None)
            if current is None:
                raise KeyError(f"no player {player_id}")
            return uow.players.save(replace(current, **{name: value}).cleaned())

    def set_going(self, regional_id: int, player_id: int, going: bool) -> None:
        """Mark (or unmark) a player as going to a tournament."""
        with self._uow() as uow:
            uow.attendance.set(regional_id, player_id, going)
        logger.info("player %d %s tournament %d", player_id, "going to" if going else "not going to", regional_id)

    def delete(self, player_id: int) -> None:
        with self._uow() as uow:
            uow.players.delete(player_id)
        logger.info("player %d deleted", player_id)
