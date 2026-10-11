#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 15:35:13.303862
Revised: 2026/10/10 15:35:13.303862

How many rows the app holds, for the diagnostics report: one COUNT per table,
in the unit of work's session.
"""

from sqlalchemy import func, select
from sqlalchemy.orm import Session

from bounty_board.adapters.sqlite.tables import NotificationRow, PlayerRow, ProductRow, RegionalRow, StoreEventRow
from bounty_board.application.ports.store import DataCounts


class SqlStatsStore:
    def __init__(self, session: Session) -> None:
        self._s = session

    def counts(self) -> DataCounts:
        def count(row: type, *where) -> int:
            return self._s.scalar(select(func.count()).select_from(row).where(*where)) or 0

        return DataCounts(
            tournaments=count(RegionalRow),
            store_events=count(StoreEventRow),
            products=count(ProductRow),
            players=count(PlayerRow),
            unread_alerts=count(NotificationRow, NotificationRow.read_at.is_(None)),
        )
