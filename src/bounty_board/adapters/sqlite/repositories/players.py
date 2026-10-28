#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:03.747944
Revised: 2026/10/27 22:34:12.706858

Saved players.
"""

from dataclasses import asdict

from sqlalchemy import select
from sqlalchemy.orm import Session

from bounty_board.adapters.sqlite.tables import PlayerRow
from bounty_board.domain.players import Player


class SqlPlayerStore:
    def __init__(self, session: Session) -> None:
        self._s = session

    def all(self) -> list[Player]:
        return [_player(r) for r in self._s.scalars(select(PlayerRow).order_by(PlayerRow.id))]

    def save(self, player: Player) -> Player:
        values = {k: v for k, v in asdict(player).items() if k != "id"}
        if player.id is None:
            row = PlayerRow(**values)
            self._s.add(row)
        else:
            row = self._s.get_one(PlayerRow, player.id)
            for name, value in values.items():
                setattr(row, name, value)
        self._s.flush()
        return _player(row)

    def delete(self, player_id: int) -> None:
        row = self._s.get(PlayerRow, player_id)
        if row is not None:
            self._s.delete(row)


def _player(row: PlayerRow) -> Player:
    return Player(
        id=row.id,
        first_name=row.first_name,
        last_name=row.last_name,
        bandai_id=row.bandai_id,
        username=row.username,
        email=row.email,
        phone_country=row.phone_country,
        phone=row.phone,
        country=row.country,
        birth_date=row.birth_date,
        email_alerts=row.email_alerts,
        alert_email=row.alert_email,
        telegram_chat_id=row.telegram_chat_id,
        telegram_alerts=row.telegram_alerts,
    )
