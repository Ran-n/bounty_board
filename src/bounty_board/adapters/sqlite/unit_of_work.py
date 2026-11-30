#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.889115
Revised: 2026/11/21 19:17:20.321757

SQLAlchemy implementation of the ``UnitOfWork`` port: one session, all
repositories sharing it, commit on clean exit, rollback when an exception escapes.
"""

from types import TracebackType
from typing import Self

from sqlalchemy import Engine
from sqlalchemy.orm import Session, sessionmaker

from bounty_board.adapters.sqlite.repositories.attendance import SqlAttendanceStore
from bounty_board.adapters.sqlite.repositories.auto_entries import SqlAutoEntryStore
from bounty_board.adapters.sqlite.repositories.auto_entry_rules import SqlAutoEntryRuleStore
from bounty_board.adapters.sqlite.repositories.events import SqlEventStore
from bounty_board.adapters.sqlite.repositories.notifications import SqlNotificationLog
from bounty_board.adapters.sqlite.repositories.players import SqlPlayerStore
from bounty_board.adapters.sqlite.repositories.prices import SqlTicketPriceStore
from bounty_board.adapters.sqlite.repositories.prizes import SqlPrizeStore
from bounty_board.adapters.sqlite.repositories.products import SqlProductStore
from bounty_board.adapters.sqlite.repositories.runs import SqlRunLog
from bounty_board.adapters.sqlite.repositories.stats import SqlStatsStore
from bounty_board.adapters.sqlite.repositories.store_events import SqlStoreEventStore
from bounty_board.adapters.sqlite.repositories.venues import SqlVenueCache


class SqlUnitOfWork:
    def __init__(self, sessions: sessionmaker[Session]) -> None:
        self._sessions = sessions
        self._session: Session | None = None

    def __enter__(self) -> Self:
        session = self._sessions()
        self._session = session
        self.events = SqlEventStore(session)
        self.store_events = SqlStoreEventStore(session)
        self.notifications = SqlNotificationLog(session)
        self.runs = SqlRunLog(session)
        self.venues = SqlVenueCache(session)
        self.prizes = SqlPrizeStore(session)
        self.prices = SqlTicketPriceStore(session)
        self.players = SqlPlayerStore(session)
        self.attendance = SqlAttendanceStore(session)
        self.auto_entries = SqlAutoEntryStore(session)
        self.auto_entry_rules = SqlAutoEntryRuleStore(session)
        self.products = SqlProductStore(session)
        self.stats = SqlStatsStore(session)
        return self

    def __exit__(
        self, exc_type: type[BaseException] | None, exc: BaseException | None, tb: TracebackType | None
    ) -> None:
        session, self._session = self._session, None
        if session is None:
            return
        try:
            if exc_type is None:
                session.commit()
            else:
                session.rollback()
        finally:
            session.close()


class SqlUnitOfWorkFactory:
    """Callable that opens a fresh ``SqlUnitOfWork`` per use."""

    def __init__(self, engine: Engine) -> None:
        self._sessions = sessionmaker(engine, expire_on_commit=False)

    def __call__(self) -> SqlUnitOfWork:
        return SqlUnitOfWork(self._sessions)
