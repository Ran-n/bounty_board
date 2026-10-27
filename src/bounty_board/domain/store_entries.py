#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:07:48.679153
Revised: 2026/10/27 16:16:20.775333

Entering store events on Bandai TCG+ with the user's own account.

Before registering, the event's entry conditions are read from TCG+ and
checked here. Anything the app can't do for the user (a questionnaire, a
team, an identity check, the store taking entries itself) is answered with
the reason, so the user knows to finish on the TCG+ site or at the store.
"""

import datetime as dt
from dataclasses import dataclass
from enum import StrEnum


class EntryOutcome(StrEnum):
    REGISTERED = "registered"
    WAITLISTED = "waitlisted"
    """The event was full; the user is on the waiting list."""
    ALREADY_ENTERED = "already_entered"
    """TCG+ already lists the user's entry (made on the site, the phone app, or before the app knew)."""
    CANCELLED = "cancelled"
    """The user's entry was withdrawn."""
    CANCEL_ON_SITE = "cancel_on_site"
    """TCG+ took no cancel from the app; the user cancels on the TCG+ page, in the app's TCG+ window."""
    STILL_ENTERED = "still_entered"
    """The TCG+ window closed and TCG+ still lists the user's entry."""
    AT_STORE = "at_store"
    """The store takes entries itself, not through TCG+."""
    NOT_OPEN = "not_open"
    CLOSED = "closed"
    EVENT_CANCELLED = "event_cancelled"
    NEEDS_SITE = "needs_site"
    """A step only the TCG+ site can do: questionnaire, team, identity check, new terms."""
    NEEDS_ADDRESS = "needs_address"
    """TCG+ wants the user's address in their profile first."""
    REFUSED = "refused"
    """TCG+ said no; ``EntryResult.detail`` says why, in TCG+'s own words."""

    @property
    def entered(self) -> bool:
        return self in (EntryOutcome.REGISTERED, EntryOutcome.WAITLISTED, EntryOutcome.ALREADY_ENTERED)


@dataclass(frozen=True, slots=True)
class EntryResult:
    outcome: EntryOutcome
    detail: str = ""


@dataclass(frozen=True, slots=True)
class EntryConditions:
    """What TCG+ says about entering one event, read just before registering."""

    at_store: bool = False
    event_cancelled: bool = False
    team: bool = False
    """Entered as a team of several players."""
    identity_check: bool = False
    """My Number card or face registration (Japan)."""
    questionnaire: bool = False
    appliable: bool = True
    """TCG+ lets this user apply right now."""
    opens_at: dt.datetime | None = None


def entry_blocker(conditions: EntryConditions, now: dt.datetime) -> EntryResult | None:
    """Why the app can't register for this event, or ``None`` when it can try."""
    c = conditions
    if c.event_cancelled:
        return EntryResult(EntryOutcome.EVENT_CANCELLED)
    if c.at_store:
        return EntryResult(EntryOutcome.AT_STORE)
    if c.team or c.identity_check or c.questionnaire:
        return EntryResult(EntryOutcome.NEEDS_SITE)
    if c.opens_at is not None and now < c.opens_at:
        return EntryResult(EntryOutcome.NOT_OPEN)
    if not c.appliable:
        return EntryResult(EntryOutcome.CLOSED)
    return None


@dataclass(frozen=True, slots=True)
class TcgPlusAccount:
    """A TCG+ account a saved player is signed in as."""

    player_name: str
    """As TCG+ names the player."""
    account_id: str = ""
    """Bandai Namco ID of the account; empty when TCG+ didn't say. Tells two saved players' accounts apart."""
