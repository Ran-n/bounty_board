#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.709137
Revised: 2026/10/05 11:14:41.721722

Ports: persistence, as repositories grouped in one unit of work.

Use cases open a unit of work, call repositories, and the unit of work commits
on a clean exit or rolls back when an exception escapes.
"""

import datetime as dt
from collections.abc import Callable
from dataclasses import dataclass
from types import TracebackType
from typing import Protocol, Self

from bounty_board.domain.diff import Diff, StoredPage, StoredRegional
from bounty_board.domain.events import EventPage, FieldChange, Regional
from bounty_board.domain.geo import Coordinates
from bounty_board.domain.players import Player
from bounty_board.domain.pricing import TicketPrice
from bounty_board.domain.prizes import PrizeGallery, PrizeTable
from bounty_board.domain.tracking import TrackedPage, TrackedRegional


@dataclass(frozen=True, slots=True)
class NewNotification:
    kind: str
    title: str
    body: str
    link: str = ""
    regional_id: int | None = None
    page_url: str | None = None


@dataclass(frozen=True, slots=True)
class Delivery:
    channel: str
    ok: bool
    error: str


@dataclass(frozen=True, slots=True)
class NotificationRecord:
    id: int
    created_at: dt.datetime
    kind: str
    title: str
    body: str
    link: str
    read: bool
    deliveries: tuple[Delivery, ...]


@dataclass(frozen=True, slots=True)
class RunOutcome:
    ok: bool
    pages_found: int = 0
    regionals_found: int = 0
    alerts: int = 0
    error: str = ""


@dataclass(frozen=True, slots=True)
class RunRecord:
    id: int
    started_at: dt.datetime
    finished_at: dt.datetime | None
    outcome: RunOutcome | None


class EventStore(Protocol):
    def is_empty(self) -> bool: ...

    def stored_pages(self) -> dict[str, StoredPage]: ...

    def apply_page_diff(self, diff: Diff[str, EventPage], now: dt.datetime) -> None: ...

    def pages(self) -> list[TrackedPage]: ...

    def stored_regionals(self, page_url: str) -> list[StoredRegional]: ...

    def apply_regional_diff(self, diff: Diff[int, Regional], now: dt.datetime) -> list[int]: ...

    def regionals(self) -> list[TrackedRegional]: ...

    def last_change(self, regional_id: int, field: str) -> dt.datetime | None: ...

    def changes(self, regional_id: int) -> list[tuple[dt.datetime, FieldChange]]: ...


class NotificationLog(Protocol):
    def add(self, notification: NewNotification, now: dt.datetime) -> int: ...

    def add_delivery(self, notification_id: int, delivery: Delivery, now: dt.datetime) -> None: ...

    def sent_since(self, kind: str, regional_id: int, since: dt.datetime | None) -> bool: ...

    def recent(self, limit: int) -> list[NotificationRecord]: ...

    def unread_count(self) -> int: ...

    def mark_all_read(self, now: dt.datetime) -> int: ...


class RunLog(Protocol):
    def start(self, now: dt.datetime) -> int: ...

    def finish(self, run_id: int, outcome: RunOutcome, now: dt.datetime) -> None: ...

    def last(self) -> RunRecord | None: ...

    def last_successful(self) -> RunRecord | None: ...


class VenueCache(Protocol):
    def known(self) -> dict[str, Coordinates | None]: ...

    def put(self, query: str, coordinates: Coordinates | None, now: dt.datetime) -> None: ...


class PrizeStore(Protocol):
    def all(self) -> dict[str, PrizeTable]: ...

    def replace(self, page_url: str, table: PrizeTable) -> None: ...

    def pictures(self) -> dict[str, PrizeGallery]: ...

    def replace_pictures(self, page_url: str, gallery: PrizeGallery) -> None: ...


class TicketPriceStore(Protocol):
    def all(self) -> dict[int, TicketPrice]: ...

    def put(self, regional_id: int, price: TicketPrice) -> None: ...

    def clear(self, regional_id: int) -> None: ...


class PlayerStore(Protocol):
    def all(self) -> list[Player]: ...

    def save(self, player: Player) -> Player:
        """Insert (``id`` None) or update; returns the player with its ``id``."""
        ...

    def delete(self, player_id: int) -> None: ...


class UnitOfWork(Protocol):
    events: EventStore
    notifications: NotificationLog
    runs: RunLog
    venues: VenueCache
    prizes: PrizeStore
    prices: TicketPriceStore
    players: PlayerStore

    def __enter__(self) -> Self: ...

    def __exit__(
        self, exc_type: type[BaseException] | None, exc: BaseException | None, tb: TracebackType | None
    ) -> None: ...


type UnitOfWorkFactory = Callable[[], UnitOfWork]
