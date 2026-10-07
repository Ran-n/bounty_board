#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.667714
Revised: 2026/10/06 11:06:27.451881

Persistence for check runs (when the site was last checked and how it went).
"""

import datetime as dt

from sqlalchemy import select
from sqlalchemy.orm import Session

from bounty_board.adapters.sqlite.tables import CheckRunRow
from bounty_board.application.ports.store import RunOutcome, RunRecord


class SqlRunLog:
    def __init__(self, session: Session) -> None:
        self._s = session

    def start(self, now: dt.datetime) -> int:
        row = CheckRunRow(started_at=now)
        self._s.add(row)
        self._s.flush()
        return row.id

    def finish(self, run_id: int, outcome: RunOutcome, now: dt.datetime) -> None:
        row = self._s.get_one(CheckRunRow, run_id)
        row.finished_at = now
        row.ok = outcome.ok
        row.pages_found = outcome.pages_found
        row.regionals_found = outcome.regionals_found
        row.alerts = outcome.alerts
        row.error = outcome.error
        row.store_events_found = outcome.store_events_found

    def last(self) -> RunRecord | None:
        return self._first(select(CheckRunRow).where(CheckRunRow.finished_at.is_not(None)))

    def last_successful(self) -> RunRecord | None:
        return self._first(select(CheckRunRow).where(CheckRunRow.ok.is_(True)))

    def _first(self, query) -> RunRecord | None:
        row = self._s.scalar(query.order_by(CheckRunRow.started_at.desc()).limit(1))
        if row is None:
            return None
        outcome = None
        if row.ok is not None:
            outcome = RunOutcome(
                row.ok, row.pages_found, row.regionals_found, row.alerts, row.error, row.store_events_found
            )
        return RunRecord(row.id, row.started_at, row.finished_at, outcome)
