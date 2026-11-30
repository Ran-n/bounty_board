#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:07:48.679153
Revised: 2026/11/21 19:17:20.614964

Entering store events on Bandai TCG+ with the user's own account.

Before registering, the event's entry conditions are read from TCG+ and
checked here. Anything the app can't do for the user (a team, an identity
check, a questionnaire with a kind of question it doesn't know, the store
taking entries itself) is answered with the reason, so the user knows to
finish on the TCG+ site or at the store.

Some events ask a questionnaire before entering (``Questionnaire``): free
text, a number, one choice or several. The app shows it and sends the
answers with the entry; ``missing_answers`` says which required questions
are still unanswered.
"""

import datetime as dt
import re
from collections.abc import Sequence
from dataclasses import dataclass
from enum import StrEnum

CLASH_WINDOW = dt.timedelta(hours=2)
"""How close two events' starts are when TCG+ takes only one of them (its ``EVEventAppliedUser002``)."""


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
    """A step only the TCG+ site can do: a questionnaire the app can't show, team, identity check, new terms."""
    MISSING_ANSWERS = "missing_answers"
    """The event's questionnaire has required questions left unanswered."""
    NEEDS_ADDRESS = "needs_address"
    """TCG+ wants the user's address in their profile first."""
    TIME_CLASH = "time_clash"
    """The user is already entered in another event starting within 2 hours; TCG+ takes one entry per time slot.
    ``EntryResult.detail`` names that event when the app knows it."""
    NOT_ENTERED = "not_entered"
    """A cancel found no entry on TCG+ (cancelled elsewhere already, or never made)."""
    REFUSED = "refused"
    """TCG+ said no; ``EntryResult.detail`` says why, in TCG+'s own words."""
    ARM_NEEDS_ANSWERS = "arm_needs_answers"
    """Not armed: the event asks a questionnaire, and answers are never kept to send at the opening."""

    @property
    def entered(self) -> bool:
        return self in (EntryOutcome.REGISTERED, EntryOutcome.WAITLISTED, EntryOutcome.ALREADY_ENTERED)


@dataclass(frozen=True, slots=True)
class EntryResult:
    outcome: EntryOutcome
    detail: str = ""


NUMBER_ANSWER = re.compile(r"-?\d+(\.\d+)?")
"""A number answer: digits, maybe signed, maybe with decimals (what a number field on the TCG+ site takes)."""


class QuestionKind(StrEnum):
    TEXT = "text"
    NUMBER = "number"
    SINGLE = "single"
    """One of the options."""
    MULTIPLE = "multiple"
    """Any of the options."""


@dataclass(frozen=True, slots=True)
class Question:
    """One question TCG+ asks before entering an event."""

    id: int
    kind: QuestionKind
    title: str
    required: bool = False
    options: tuple[str, ...] = ()
    """The choices of a ``SINGLE`` or ``MULTIPLE`` question, as TCG+ words them."""


@dataclass(frozen=True, slots=True)
class Answer:
    question: Question
    values: tuple[str, ...]
    """One value for text, number and single choice; the ticked options, in the order ticked, for multiple."""


@dataclass(frozen=True, slots=True)
class Questionnaire:
    """What TCG+ asks before entering an event; no questions when it asks nothing."""

    questions: tuple[Question, ...] = ()
    """In TCG+'s order."""
    intro: str = ""
    """Shown above the questions."""
    unsupported: bool = False
    """It has a kind of question the app can't show, so the entry is left to the TCG+ site."""


def answered(answer: Answer) -> bool:
    """Whether the answer is a usable one for its question: not blank, a number for a number question, and only
    the question's own options for a choice."""
    q, values = answer.question, answer.values
    if not values or not all(v.strip() for v in values):
        return False
    if q.kind is QuestionKind.MULTIPLE:
        return set(values) <= set(q.options)
    if len(values) != 1:
        return False
    if q.kind is QuestionKind.SINGLE:
        return values[0] in q.options
    return q.kind is not QuestionKind.NUMBER or NUMBER_ANSWER.fullmatch(values[0].strip()) is not None


def missing_answers(questions: Sequence[Question], answers: Sequence[Answer]) -> list[Question]:
    """The required questions without a usable answer, in order."""
    done = {a.question.id for a in answers if answered(a)}
    return [q for q in questions if q.required and q.id not in done]


@dataclass(frozen=True, slots=True)
class EntryConditions:
    """What TCG+ says about entering one event, read just before registering."""

    at_store: bool = False
    event_cancelled: bool = False
    team: bool = False
    """Entered as a team of several players."""
    identity_check: bool = False
    """My Number card or face registration (Japan)."""
    questionnaire: Questionnaire = Questionnaire()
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
    if c.team or c.identity_check or c.questionnaire.unsupported:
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
