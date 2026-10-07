#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/07 16:17:31.965420
Revised: 2026/10/07 16:17:31.965420

Who is going to which tournament.
"""

from sqlalchemy import delete, select
from sqlalchemy.orm import Session

from bounty_board.adapters.sqlite.tables import AttendanceRow


class SqlAttendanceStore:
    def __init__(self, session: Session) -> None:
        self._s = session

    def all(self) -> dict[int, frozenset[int]]:
        going: dict[int, set[int]] = {}
        for row in self._s.scalars(select(AttendanceRow)):
            going.setdefault(row.regional_id, set()).add(row.player_id)
        return {regional_id: frozenset(players) for regional_id, players in going.items()}

    def set(self, regional_id: int, player_id: int, going: bool) -> None:
        if going:
            self._s.merge(AttendanceRow(regional_id=regional_id, player_id=player_id))
        else:
            self._s.execute(
                delete(AttendanceRow).where(
                    AttendanceRow.regional_id == regional_id, AttendanceRow.player_id == player_id
                )
            )
        self._s.flush()
