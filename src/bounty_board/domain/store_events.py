#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:25.612163
Revised: 2026/10/06 11:06:25.612163

Store events: tournaments local game stores list on Bandai TCG+ (Store
Tournaments, Store Championships, Extra Grand Battles for stores, ...).

Unlike Regionals these come with a stable ID, an exact start time, map
coordinates and an entry fee, so identity is the ID and nothing is guessed
from text. Changes are tracked field by field in display form, so a change
record reads the same as what the user saw.
"""

import datetime as dt
from collections.abc import Callable
from dataclasses import dataclass, field

from bounty_board.domain.diff import Diff, Match
from bounty_board.domain.events import FieldChange
from bounty_board.domain.geo import Coordinates
from bounty_board.domain.pricing import Money

TCG_PLUS_EVENT_URL = "https://www.bandai-tcg-plus.com/event/{}"


@dataclass(frozen=True, slots=True)
class StoreEvent:
    id: int
    """TCG+ event ID."""
    store_id: int
    """TCG+ organizer ID."""
    store_name: str
    series: str
    """Event series title, e.g. "[October 2026] OP Store Tournament Event"."""
    starts_at: dt.datetime
    """Aware, in the store's own time zone."""
    address: str
    coordinates: Coordinates | None
    entry_fee: Money | None
    capacity: int | None
    """``None`` when the store hides it."""
    lottery: bool
    """Places are drawn by lottery instead of first come, first served."""
    registration_opens_at: dt.datetime | None
    cancelled: bool = False
    store_link: str = ""
    """The store's website or social page, when it gives one."""
    listed_at: dt.datetime | None = None
    """When the store created the event on TCG+."""

    @property
    def link(self) -> str:
        return TCG_PLUS_EVENT_URL.format(self.id)


@dataclass(frozen=True, slots=True)
class StoredStoreEvent:
    event: StoreEvent
    removed: bool = False


@dataclass(frozen=True, slots=True)
class TrackedStoreEvent:
    event: StoreEvent
    first_seen: dt.datetime
    removed_at: dt.datetime | None
    last_changed_at: dt.datetime | None


def fee_text(fee: Money | None) -> str:
    if fee is None:
        return ""
    return "Free" if fee.amount_minor == 0 else fee.label()


def _when(moment: dt.datetime | None) -> str:
    return "" if moment is None else f"{moment:%a %d %b %Y %H:%M}"


def _yes_no(value: bool) -> str:
    return "yes" if value else "no"


STORE_EVENT_FIELDS: dict[str, Callable[[StoreEvent], str]] = {
    "starts_at": lambda e: _when(e.starts_at),
    "address": lambda e: e.address,
    "series": lambda e: e.series,
    "entry_fee": lambda e: fee_text(e.entry_fee),
    "capacity": lambda e: "" if e.capacity is None else str(e.capacity),
    "lottery": lambda e: _yes_no(e.lottery),
    "registration_opens_at": lambda e: _when(e.registration_opens_at),
    "cancelled": lambda e: _yes_no(e.cancelled),
}
"""Tracked fields and how each is shown; a change is recorded when the shown text changes."""


def store_event_changes(old: StoreEvent, new: StoreEvent) -> tuple[FieldChange, ...]:
    return tuple(
        FieldChange(name, shown(old), shown(new))
        for name, shown in STORE_EVENT_FIELDS.items()
        if shown(old) != shown(new)
    )


def diff_store_events(
    stored: dict[int, StoredStoreEvent],
    fetched: list[StoreEvent],
    expected: Callable[[StoreEvent], bool],
) -> Diff[int, StoreEvent]:
    """Compare by TCG+ ID.

    Only stored events for which ``expected`` holds can be reported removed:
    an event that has started, or now lies outside the searched area, is
    missing from the list for that reason alone.
    """
    result: Diff[int, StoreEvent] = Diff()
    seen = set()
    for event in fetched:
        seen.add(event.id)
        old = stored.get(event.id)
        if old is None:
            result.added.append(event)
        else:
            result.matched.append(Match(event.id, event, store_event_changes(old.event, event), old.removed))
    result.removed = [i for i, s in stored.items() if i not in seen and not s.removed and expected(s.event)]
    return result


@dataclass(frozen=True, slots=True)
class StoreListing:
    """What one search returned. ``complete`` is false when it was cut short (too many pages)."""

    events: list[StoreEvent] = field(default_factory=list)
    complete: bool = True
