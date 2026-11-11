#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:25.612163
Revised: 2026/11/11 17:09:35.495583

Store events: tournaments local game stores list on Bandai TCG+ (Store
Tournaments, Store Championships, Extra Grand Battles for stores, ...).

Unlike Regionals these come with a stable ID, an exact start time, map
coordinates and an entry fee, so identity is the ID and nothing is guessed
from text. Changes are tracked field by field in display form, so a change
record reads the same as what the user saw.
"""

import datetime as dt
import re
from collections.abc import Callable, Iterable
from dataclasses import dataclass, field

from bounty_board.domain.diff import Diff, Match
from bounty_board.domain.events import FieldChange
from bounty_board.domain.geo import Coordinates
from bounty_board.domain.pricing import Money
from bounty_board.i18n import format_date, t

TCG_PLUS_EVENT_URL = "https://www.bandai-tcg-plus.com/event/{}"

STORE_EVENT_KINDS: tuple[tuple[str, tuple[str, ...]], ...] = (
    ("Store Tournament", ("store tournament", "standard battle")),
    ("Store Championship", ("store championship",)),
    ("Pre-release", ("pre-release", "prerelease", "pre release")),
    ("Release Event", ("release event", "launch event")),
    ("Pirates Party", ("pirates party",)),
    ("Extra Grand Battle", ("extra grand battle",)),
    ("Treasure Cup", ("treasure cup",)),
)
"""Event types in display order, each with the words that give it away in a series title (first match wins)."""
OTHER_KIND = "Other"
"""Type of a series none of ``STORE_EVENT_KINDS`` matches and whose title names nothing once dates are gone.

In the alert settings it also stands for every type named from its own title."""
ALL_STORE_EVENT_KINDS = (*(kind for kind, _ in STORE_EVENT_KINDS), OTHER_KIND)
"""Every store event type the alert settings list, in display order, "Other" last."""

_MONTH = (
    r"january|february|march|april|may|june|july|august|september|october|november|december"
    r"|jan|feb|mar|apr|jun|jul|aug|sept|sep|oct|nov|dec"
)
_TITLE_NOISE = re.compile(
    r"\[[^\]]*\]|\([^)]*\)"  # [October 2026], [Official Shop], (Season 2), [EU]
    r"|\b(?:19|20)\d{2}\b|\bvol\.?\s*\d+\b"  # 2026, Vol.3
    rf"|\b(?:{_MONTH})\b(?:\s*[-–]\s*\b(?:{_MONTH})\b)?"  # October, Oct-Dec, September-October
    r"|\bone piece card game\b|\bOP\b|\bfor stores?\b",
    re.IGNORECASE,
)
_TITLE_EDGES = " -–:|·,."


def store_event_kind(series: str) -> str:
    """Event type of a series title, e.g. "Pirates Party 2026 Vol.3" → "Pirates Party".

    A title none of ``STORE_EVENT_KINDS`` matches is its own type, named by
    the title without its dates and tags ("Girls Cup 2026 Vol.1" → "Girls
    Cup"), so a new kind of event shows by name instead of as "Other".
    """
    text = series.casefold()
    known = next((kind for kind, words in STORE_EVENT_KINDS if any(w in text for w in words)), None)
    if known is not None:
        return known
    named = " ".join(_TITLE_NOISE.sub(" ", series).split()).strip(_TITLE_EDGES)
    return named or OTHER_KIND


def alert_kind(kind: str) -> str:
    """The type as the alert settings list it: a type named from its own title counts as "Other"."""
    return kind if kind in ALL_STORE_EVENT_KINDS else OTHER_KIND


def store_event_kinds(events: Iterable["StoreEvent"]) -> list[str]:
    """Types present among ``events``: the known ones in display order, then the named ones A-Z, "Other" last."""
    present = {e.kind for e in events}
    known = [k for k, _ in STORE_EVENT_KINDS if k in present]
    named = sorted(present - set(ALL_STORE_EVENT_KINDS), key=str.casefold)
    return known + named + ([OTHER_KIND] if OTHER_KIND in present else [])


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

    @property
    def kind(self) -> str:
        """Event type read from the series title (see ``STORE_EVENT_KINDS``)."""
        return store_event_kind(self.series)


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


_WEEKDAYS = ("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")
_MONTHS = ("Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec")
_FREE, _YES, _NO = "Free", "yes", "no"


def fee_text(fee: Money | None) -> str:
    """The entry fee as shown, in the language in use ("Free" for zero)."""
    return shown_value("entry_fee", _fee(fee))


def _fee(fee: Money | None) -> str:
    if fee is None:
        return ""
    return _FREE if fee.amount_minor == 0 else fee.label()


def _when(moment: dt.datetime | None) -> str:
    """Language-neutral form ("Sat 04 Oct 2026 10:00"), whatever the system locale."""
    if moment is None:
        return ""
    return f"{_WEEKDAYS[moment.weekday()]} {moment.day:02d} {_MONTHS[moment.month - 1]} {moment:%Y %H:%M}"


def _local(moment: dt.datetime | None) -> dt.datetime | None:
    """``moment`` on this PC's clock, as the registration opening alert shows it.

    ``starts_at`` stays on the store's own clock, as that alert shows it."""
    return None if moment is None else moment.astimezone()


def _yes_no(value: bool) -> str:
    return _YES if value else _NO


STORE_EVENT_FIELDS: dict[str, Callable[[StoreEvent], str]] = {
    "starts_at": lambda e: _when(e.starts_at),
    "address": lambda e: e.address,
    "series": lambda e: e.series,
    "entry_fee": lambda e: _fee(e.entry_fee),
    "capacity": lambda e: "" if e.capacity is None else str(e.capacity),
    "lottery": lambda e: _yes_no(e.lottery),
    "registration_opens_at": lambda e: _when(_local(e.registration_opens_at)),
    "cancelled": lambda e: _yes_no(e.cancelled),
}
"""Tracked fields and their stored form; a change is recorded when that form changes.

The stored form is the same in every language, so switching language never
looks like a change; ``shown_value`` turns it into the language in use."""


def shown_value(name: str, stored: str) -> str:
    """A stored field value (see ``STORE_EVENT_FIELDS``) in the language in use; other values unchanged."""
    if stored == _FREE and name == "entry_fee":
        return t("store.free")
    if stored in (_YES, _NO) and name in ("lottery", "cancelled"):
        return t("common.yes" if stored == _YES else "common.no")
    if stored and name in ("starts_at", "registration_opens_at"):
        moment = _parse_when(stored)
        return format_date(moment, "weekday_date_time") if moment else stored
    return stored


def _parse_when(text: str) -> dt.datetime | None:
    try:
        weekday, day, month, year, clock = text.split()
        hour, minute = clock.split(":")
        moment = dt.datetime(int(year), _MONTHS.index(month) + 1, int(day), int(hour), int(minute))
    except ValueError:
        return None
    return moment if _WEEKDAYS[moment.weekday()] == weekday else None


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
