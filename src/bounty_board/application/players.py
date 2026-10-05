#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:03.681665
Revised: 2026/10/05 11:15:03.681665

Use case: the players whose details are copied into registration forms.
"""

import logging
from dataclasses import replace

from bounty_board.application.clock import Clock, local_date
from bounty_board.application.ports.store import UnitOfWorkFactory
from bounty_board.domain.players import Player, field_error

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
        """Save one field. Raises ``InvalidPlayerField`` (nothing saved) when the value doesn't fit."""
        error = field_error(name, value, local_date(self._clock()))
        if error is not None:
            raise InvalidPlayerField(error)
        with self._uow() as uow:
            current = next((p for p in uow.players.all() if p.id == player_id), None)
            if current is None:
                raise KeyError(f"no player {player_id}")
            saved = uow.players.save(replace(current, **{name: value}).cleaned())
        logger.info("player %d: %s saved", player_id, name)  # never log the value itself: it's personal data
        return saved

    def delete(self, player_id: int) -> None:
        with self._uow() as uow:
            uow.players.delete(player_id)
        logger.info("player %d deleted", player_id)
