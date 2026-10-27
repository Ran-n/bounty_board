#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 12:40:08.896306
Revised: 2026/10/19 12:41:14.778752

The full page of one store event, as the TCG+ app shows it: how many have
entered out of how many places, how places are given, when registration
opens and closes, the game format, the store's conditions and notes, the
event's description, the store's phone and the changes TCG+ logged.

Read on demand (one request per event) rather than with every search, so
none of it is stored or tracked; ``StoreEvent`` stays what the alerts diff.
"""

import datetime as dt
from dataclasses import dataclass
from enum import StrEnum


class EventStatus(StrEnum):
    """Where the event is in its life on TCG+ (its ``status_id``)."""

    ACCEPTING = "accepting"
    CLOSED = "closed"
    """Registration is over; the event hasn't started."""
    DRAWN = "drawn"
    """The lottery has picked who plays."""
    RUNNING = "running"
    FINISHED = "finished"
    UNKNOWN = "unknown"


@dataclass(frozen=True, slots=True)
class LoggedChange:
    """One field the store changed, as TCG+ logged it."""

    at: dt.datetime
    field: str
    """A ``STORE_EVENT_FIELDS`` name (or ``end_date`` / ``registration_closes_at``) when known, else TCG+'s own
    item name in words."""
    old: str
    new: str


@dataclass(frozen=True, slots=True)
class StoreEventDetails:
    event_id: int
    status: EventStatus
    applicants: int
    """Players entered so far."""
    capacity: int | None
    """``None`` when the store hides it."""
    full: bool
    lottery: bool
    registration_opens_at: dt.datetime | None
    registration_closes_at: dt.datetime | None
    formats: tuple[str, ...]
    """Game formats by name, e.g. "Constructed : Standard Regulation"."""
    team_size: int
    """Players per team; 1 for a singles event."""
    conditions: str
    """Who may play and with what, set by the organiser (e.g. a themed battle's allowed leaders)."""
    notes: str
    """The store's own notes."""
    description: str
    """The event series' text, the same for every store running it."""
    phone: str
    banner_url: str
    identity_check: bool
    """Players must prove who they are to enter or check in."""
    at_store_only: bool
    """Entry is taken at the store, not through TCG+."""
    changes: tuple[LoggedChange, ...] = ()
    read_at: dt.datetime | None = None
    """When the app read it from TCG+."""

    @property
    def places_left(self) -> int | None:
        """Places still free; ``None`` when the capacity is hidden or places are drawn by lottery."""
        if self.capacity is None or self.lottery:
            return None
        return 0 if self.full else max(self.capacity - self.applicants, 0)
