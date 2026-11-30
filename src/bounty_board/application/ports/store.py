#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.709137
Revised: 2026/11/21 19:17:20.183884

Ports: persistence, as repositories grouped in one unit of work.

Use cases open a unit of work, call repositories, and the unit of work commits
on a clean exit or rolls back when an exception escapes.
"""

import datetime as dt
from collections.abc import Callable, Collection
from dataclasses import dataclass
from types import TracebackType
from typing import Protocol, Self

from bounty_board.domain.auto_entries import Armed
from bounty_board.domain.auto_entry_rules import AutoEntryRule
from bounty_board.domain.diff import Diff, StoredPage, StoredRegional
from bounty_board.domain.events import EventPage, FieldChange, Regional
from bounty_board.domain.geo import Coordinates, Place
from bounty_board.domain.players import Player
from bounty_board.domain.pricing import TicketPrice
from bounty_board.domain.prizes import PrizeGallery, PrizeTable
from bounty_board.domain.products import Product, StoredProduct, TrackedProduct
from bounty_board.domain.store_events import StoredStoreEvent, StoreEvent, TrackedStoreEvent
from bounty_board.domain.tracking import TrackedPage, TrackedRegional


@dataclass(frozen=True, slots=True)
class NewNotification:
    kind: str
    title: str
    body: str
    link: str = ""
    regional_id: int | None = None
    page_url: str | None = None
    store_event_id: int | None = None
    product_id: int | None = None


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
    store_events_found: int = 0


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

    def add_page_changes(self, url: str, changes: tuple[FieldChange, ...], now: dt.datetime) -> None: ...

    def page_changes(self, url: str) -> list[tuple[dt.datetime, FieldChange]]: ...

    def stored_regionals(self, page_url: str) -> list[StoredRegional]: ...

    def apply_regional_diff(self, diff: Diff[int, Regional], now: dt.datetime) -> list[int]: ...

    def regionals(self) -> list[TrackedRegional]: ...

    def last_change(self, regional_id: int, field: str) -> dt.datetime | None: ...

    def changes(self, regional_id: int) -> list[tuple[dt.datetime, FieldChange]]: ...


class StoreEventStore(Protocol):
    def stored(self) -> dict[int, StoredStoreEvent]: ...

    def apply_diff(self, diff: Diff[int, StoreEvent], now: dt.datetime) -> None: ...

    def tracked(self) -> list[TrackedStoreEvent]: ...

    def last_sync(self) -> dt.datetime | None:
        """When the latest successful search was stored (``None`` before the first)."""
        ...

    def last_change(self, event_id: int, field: str) -> dt.datetime | None: ...

    def changes(self, event_id: int) -> list[tuple[dt.datetime, FieldChange]]: ...

    def store_names(self) -> dict[int, str]: ...


class NotificationLog(Protocol):
    def add(self, notification: NewNotification, now: dt.datetime) -> int: ...

    def add_delivery(self, notification_id: int, delivery: Delivery, now: dt.datetime) -> None: ...

    def sent_since(self, kind: str, regional_id: int, since: dt.datetime | None) -> bool: ...

    def sent_for_store_event(self, kind: str, event_id: int, since: dt.datetime | None) -> bool: ...

    def sent_for_page(self, kind: str, page_url: str, since: dt.datetime | None) -> bool: ...

    def sent_for_product(self, kind: str, product_id: int, since: dt.datetime | None) -> bool: ...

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

    def countries(self) -> dict[str, str | None]:
        """Country code per looked-up venue: empty when the lookup gave none, ``None`` when never asked."""
        ...

    def put(self, query: str, place: Place | None, now: dt.datetime) -> None: ...


class PrizeStore(Protocol):
    def all(self) -> dict[str, PrizeTable]: ...

    def replace(self, page_url: str, table: PrizeTable) -> None: ...

    def pictures(self) -> dict[str, PrizeGallery]: ...

    def replace_pictures(self, page_url: str, gallery: PrizeGallery) -> None: ...


class TicketPriceStore(Protocol):
    def all(self) -> dict[int, TicketPrice]: ...

    def put(self, regional_id: int, price: TicketPrice) -> None: ...


class PlayerStore(Protocol):
    def all(self) -> list[Player]: ...

    def save(self, player: Player) -> Player:
        """Insert (``id`` None) or update; returns the player with its ``id``."""
        ...

    def delete(self, player_id: int) -> None: ...


class AttendanceStore(Protocol):
    def all(self) -> dict[int, frozenset[int]]:
        """IDs of the players going, per tournament (only tournaments someone is going to)."""
        ...

    def set(self, regional_id: int, player_id: int, going: bool) -> None: ...


class AutoEntryStore(Protocol):
    def armed(self) -> list[Armed]:
        """Every arm, in the order armed (who is entered first)."""
        ...

    def arm(self, player_id: int, event_id: int, at: dt.datetime) -> None:
        """Arm the player for the store event; an arm already there keeps its place."""
        ...

    def disarm(self, player_id: int, event_id: int) -> None: ...


class AutoEntryRuleStore(Protocol):
    def all(self) -> list[AutoEntryRule]:
        """Every player's rules, each player's in their card's order."""
        ...

    def save(self, rule: AutoEntryRule) -> AutoEntryRule:
        """Add the rule (no ``id``) or replace the stored one; returns it as stored. Raises ``KeyError`` when the
        rule to replace is gone."""
        ...

    def delete(self, rule_id: int) -> None: ...

    def skip(self, player_id: int, event_id: int) -> None:
        """The player was disarmed for the event by hand: no rule arms it again."""
        ...

    def skipped(self) -> set[tuple[int, int]]:
        """(player ID, store event ID) of every event a player was disarmed for by hand."""
        ...


class ProductStore(Protocol):
    def stored(self) -> list[StoredProduct]: ...

    def apply_diff(
        self, diff: Diff[int, Product], now: dt.datetime, announced: Collection[tuple[str, str]] = ()
    ) -> None:
        """Store the read; ``announced`` holds the keys of the added products that were news."""
        ...

    def tracked(self) -> list[TrackedProduct]: ...

    def last_read(self) -> dt.datetime | None:
        """When the latest read of the list was stored (``None`` before the first)."""
        ...

    def last_change(self, product_id: int, field: str) -> dt.datetime | None: ...

    def changes(self, product_id: int) -> list[tuple[dt.datetime, FieldChange]]: ...


@dataclass(frozen=True, slots=True)
class DataCounts:
    """How much the app holds, for a diagnostics report: counts only, never rows."""

    tournaments: int
    store_events: int
    products: int
    players: int
    unread_alerts: int


class StatsStore(Protocol):
    def counts(self) -> DataCounts: ...


class UnitOfWork(Protocol):
    # Read-only members: a mutable protocol attribute is invariant, so an implementation
    # that exposes a concrete store (SqlEventStore for EventStore) would not conform.
    @property
    def events(self) -> EventStore: ...

    @property
    def store_events(self) -> StoreEventStore: ...

    @property
    def notifications(self) -> NotificationLog: ...

    @property
    def runs(self) -> RunLog: ...

    @property
    def venues(self) -> VenueCache: ...

    @property
    def prizes(self) -> PrizeStore: ...

    @property
    def prices(self) -> TicketPriceStore: ...

    @property
    def players(self) -> PlayerStore: ...

    @property
    def attendance(self) -> AttendanceStore: ...

    @property
    def auto_entries(self) -> AutoEntryStore: ...

    @property
    def auto_entry_rules(self) -> AutoEntryRuleStore: ...

    @property
    def products(self) -> ProductStore: ...

    @property
    def stats(self) -> StatsStore: ...

    def __enter__(self) -> Self: ...

    def __exit__(
        self, exc_type: type[BaseException] | None, exc: BaseException | None, tb: TracebackType | None
    ) -> None: ...


type UnitOfWorkFactory = Callable[[], UnitOfWork]
