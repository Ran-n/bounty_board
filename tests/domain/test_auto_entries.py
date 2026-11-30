#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 18:34:02.507882
Revised: 2026/11/21 18:34:28.167251

The automatic entries' pure rules: when to fire by TCG+'s clock, which
answers mean "too early", when an arm is dropped, and what can be armed.
"""

import datetime as dt

import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.domain.auto_entries import (
    HALF_SECOND,
    LATE_LIMIT,
    TOO_EARLY_GRACE,
    WARM_UP,
    Drop,
    arm_refusal,
    clock_offset,
    fire_at,
    retry_worthy,
    stale,
    warm_up_at,
)
from bounty_board.domain.store_entries import (
    EntryConditions,
    EntryOutcome,
    EntryResult,
    Question,
    QuestionKind,
    Questionnaire,
)

OPENS = dt.datetime(2026, 11, 22, 9, 0, tzinfo=dt.UTC)
STARTS = OPENS + dt.timedelta(days=5)
SECOND = dt.timedelta(seconds=1)


def test_a_server_clock_ahead_fires_earlier_and_behind_later():
    assert fire_at(OPENS, 3 * SECOND) == OPENS - 3 * SECOND
    assert fire_at(OPENS, -2 * SECOND) == OPENS + 2 * SECOND
    assert warm_up_at(OPENS, 3 * SECOND) == OPENS - 3 * SECOND - WARM_UP


def test_the_offset_takes_the_middle_of_the_header_second():
    received = OPENS
    assert clock_offset(received + 2 * SECOND, received) == 2 * SECOND + HALF_SECOND
    assert clock_offset(received, received) == HALF_SECOND


@given(st.integers(min_value=-3600_000, max_value=3600_000))
def test_firing_at_the_offset_lands_on_the_opening_by_the_server_clock(ms):
    offset = dt.timedelta(milliseconds=ms)
    assert fire_at(OPENS, offset) + offset == OPENS  # the PC's time plus the offset is TCG+'s time


@pytest.mark.parametrize(
    ("outcome", "since", "again"),
    [
        (EntryOutcome.NOT_OPEN, dt.timedelta(seconds=30), True),
        (EntryOutcome.CLOSED, dt.timedelta(seconds=9), True),
        (EntryOutcome.CLOSED, TOO_EARLY_GRACE - dt.timedelta(milliseconds=1), True),
        (EntryOutcome.CLOSED, TOO_EARLY_GRACE, False),
        (EntryOutcome.CLOSED, dt.timedelta(seconds=11), False),
        (EntryOutcome.REGISTERED, dt.timedelta(0), False),
        (EntryOutcome.TIME_CLASH, dt.timedelta(0), False),
        (EntryOutcome.REFUSED, dt.timedelta(0), False),
    ],
)
def test_only_too_early_answers_are_tried_again(outcome, since, again):
    assert retry_worthy(outcome, since) is again


def test_an_arm_is_dropped_once_the_event_started_or_the_opening_is_a_day_gone():
    assert stale(OPENS, STARTS, STARTS) is Drop.STARTED
    assert stale(OPENS, STARTS, OPENS + dt.timedelta(hours=23)) is None
    assert stale(OPENS, STARTS, OPENS + LATE_LIMIT) is None
    assert stale(OPENS, STARTS, OPENS + LATE_LIMIT + SECOND) is Drop.TOO_LATE
    assert stale(None, STARTS, OPENS) is None


ASKS = Questionnaire((Question(1, QuestionKind.TEXT, "Deck?", True),))


@pytest.mark.parametrize(
    ("conditions", "blocked", "refusal"),
    [
        (EntryConditions(), EntryResult(EntryOutcome.NOT_OPEN), None),
        (EntryConditions(questionnaire=ASKS), EntryResult(EntryOutcome.NOT_OPEN), EntryOutcome.ARM_NEEDS_ANSWERS),
        (EntryConditions(), EntryResult(EntryOutcome.AT_STORE), EntryOutcome.AT_STORE),
        (EntryConditions(), EntryResult(EntryOutcome.NEEDS_SITE), EntryOutcome.NEEDS_SITE),
    ],
)
def test_only_an_event_not_open_and_asking_nothing_can_be_armed(conditions, blocked, refusal):
    result = arm_refusal(conditions, blocked)
    assert (result.outcome if result else None) is refusal
