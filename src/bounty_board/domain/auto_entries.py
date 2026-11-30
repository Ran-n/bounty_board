#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 18:15:17.779888
Revised: 2026/11/21 18:34:24.864359

Automatic entries: a player armed for a store event is entered on Bandai
TCG+ by the app itself, the moment registration opens.

The rules here are pure, so they are tested without threads or clocks: when
to read the event once more before the opening (``WARM_UP``), when to send
the entry by TCG+'s clock (``fire_at``), which answers are worth one more try
a second later (``retry_worthy``), and when an arm is dropped instead of
fired (``stale``).

TCG+'s clock is read from the ``Date`` header of its answers, which counts
whole seconds: the server's time at that moment lies anywhere in the second
after it, so the middle of that second is taken (``clock_offset``). A send
half a second early only costs one retry; half a second late can lose the
place.
"""

import datetime as dt
from dataclasses import dataclass
from enum import StrEnum

from bounty_board.domain.store_entries import EntryConditions, EntryOutcome, EntryResult

WARM_UP = dt.timedelta(seconds=90)
"""How long before the opening the event is read again with each armed player's session (renewing it then, not at
the opening second) and TCG+'s clock is measured."""
FIRE_TRIES = 5
"""At most this many entry calls per player and opening: TCG+'s firewall locks every player out after a burst."""
RETRY_GAP = dt.timedelta(seconds=1)
"""Between one try and the next for a player TCG+ answered "too early"."""
TOO_EARLY_GRACE = dt.timedelta(seconds=10)
"""For this long after the opening, "closed" is taken as "not open yet": TCG+'s caches may lag a moment."""
LATE_LIMIT = dt.timedelta(hours=24)
"""An opening missed (app closed, PC asleep) by less than this still fires when the app is back."""
MAX_SLEEP = dt.timedelta(seconds=30)
"""The timer looks at the wall clock at least this often, so a PC waking from sleep can't miss an opening."""
HALF_SECOND = dt.timedelta(milliseconds=500)


class Drop(StrEnum):
    """Why an arm is dropped without firing."""

    STARTED = "started"
    TOO_LATE = "too_late"
    REMOVED = "removed"
    CANCELLED = "cancelled"


@dataclass(frozen=True, slots=True)
class Armed:
    """A player armed for a store event; ``armed_at`` orders who is entered first."""

    player_id: int
    event_id: int
    armed_at: dt.datetime


def clock_offset(server_date: dt.datetime, received_at: dt.datetime) -> dt.timedelta:
    """TCG+'s clock minus the PC's, from an answer's ``Date`` header (whole seconds) and when it arrived."""
    return server_date + HALF_SECOND - received_at


def fire_at(opens_at: dt.datetime, offset: dt.timedelta) -> dt.datetime:
    """The PC's time at which TCG+'s clock reads ``opens_at``."""
    return opens_at - offset


def warm_up_at(opens_at: dt.datetime, offset: dt.timedelta) -> dt.datetime:
    return fire_at(opens_at, offset) - WARM_UP


def retry_worthy(outcome: EntryOutcome, since_opening: dt.timedelta) -> bool:
    """Whether TCG+'s answer means "too early", so the same entry is sent again a second later."""
    if outcome is EntryOutcome.NOT_OPEN:
        return True
    return outcome is EntryOutcome.CLOSED and since_opening < TOO_EARLY_GRACE


def stale(opens_at: dt.datetime | None, starts_at: dt.datetime, now: dt.datetime) -> Drop | None:
    """Why an arm can't fire any more (the event started, or its opening was missed too long ago), else ``None``."""
    if starts_at <= now:
        return Drop.STARTED
    if opens_at is not None and now - opens_at > LATE_LIMIT:
        return Drop.TOO_LATE
    return None


def arm_refusal(conditions: EntryConditions, blocked: EntryResult) -> EntryResult | None:
    """Why a player can't be armed (or stay armed) for an event that ``entry_blocker`` found ``blocked``;
    ``None`` when they can: only an event not open yet, asking no questions, is armed."""
    if blocked.outcome is not EntryOutcome.NOT_OPEN:
        return blocked
    if conditions.questionnaire.questions:
        return EntryResult(EntryOutcome.ARM_NEEDS_ANSWERS)
    return None
