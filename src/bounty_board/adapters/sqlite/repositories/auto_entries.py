#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 18:17:17.368159
Revised: 2026/11/21 18:34:25.777427

Players armed to be entered in store events the moment registration opens.
"""

import datetime as dt

from sqlalchemy import delete, select
from sqlalchemy.orm import Session

from bounty_board.adapters.sqlite.tables import AutoEntryRow
from bounty_board.domain.auto_entries import Armed


class SqlAutoEntryStore:
    def __init__(self, session: Session) -> None:
        self._s = session

    def armed(self) -> list[Armed]:
        rows = self._s.scalars(
            select(AutoEntryRow).order_by(AutoEntryRow.armed_at, AutoEntryRow.player_id, AutoEntryRow.store_event_id)
        )
        return [Armed(r.player_id, r.store_event_id, r.armed_at) for r in rows]

    def arm(self, player_id: int, event_id: int, at: dt.datetime) -> None:
        """Arm the player; an arm already there keeps its place in the order."""
        if self._s.get(AutoEntryRow, (player_id, event_id)) is None:
            self._s.add(AutoEntryRow(player_id=player_id, store_event_id=event_id, armed_at=at))
            self._s.flush()

    def disarm(self, player_id: int, event_id: int) -> None:
        self._s.execute(
            delete(AutoEntryRow).where(AutoEntryRow.player_id == player_id, AutoEntryRow.store_event_id == event_id)
        )
        self._s.flush()
