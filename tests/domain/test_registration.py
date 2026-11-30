#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:18.195463
Revised: 2026/11/15 00:18:23.442156
"""

import datetime as dt

import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.domain.registration import (
    OPENING_GRACE,
    find_registration_note,
    opening_due,
    parse_registration_opening,
)

TODAY = dt.date(2026, 7, 1)
EVENT = dt.date(2026, 9, 5)


def utc(*args) -> dt.datetime:
    return dt.datetime(*args, tzinfo=dt.UTC)


@pytest.mark.parametrize(
    ("note", "expected"),
    [
        ("Registration begins 2nd August 9AM(CEST)", utc(2026, 8, 2, 7)),
        ("Registration begins August 2, 9:30 PM BST", utc(2026, 8, 2, 20, 30)),
        ("Registration opens 12 July 2026 18:00 (UTC)", utc(2026, 7, 12, 18)),
        ("Registration will open on 1st of August at 12AM EDT", utc(2026, 8, 1, 4)),
        ("Registration starts 3 August", utc(2026, 8, 3, 0)),
        ("Registration begins 20th August 10AM AEST", utc(2026, 8, 20, 0)),
    ],
)
def test_parses_opening_moment(note, expected):
    assert parse_registration_opening(note, EVENT, TODAY) == expected


@pytest.mark.regression
@pytest.mark.parametrize(
    ("note", "expected"),
    [
        ("Registration opens at 9AM CEST on 2 August 2026", utc(2026, 8, 2, 7)),
        ("Registration opens at 18:30 (BST), August 2", utc(2026, 8, 2, 17, 30)),
        ("Registration opens 9AM on 2 August (CEST)", utc(2026, 8, 2, 7)),
        ("Registration opens 2 August 9AM, not 8PM JST as said before", utc(2026, 8, 2, 0)),
    ],
)
def test_a_time_or_zone_written_before_the_date_counts_too(note, expected):
    """Only the text after the date was searched: "9AM CEST on 2 August" opened at midnight UTC. What follows
    the date still wins when both sides name one."""
    assert parse_registration_opening(note, EVENT, TODAY) == expected


def test_year_inferred_before_event_crosses_new_year():
    # Event in January 2027; "December" must mean December 2026.
    assert parse_registration_opening("Registration begins 1st December", dt.date(2027, 1, 15), TODAY) == utc(
        2026, 12, 1
    )


def test_without_event_date_uses_today_as_reference():
    assert parse_registration_opening("Registration begins 2nd June", None, TODAY) == utc(2026, 6, 2)


@pytest.mark.parametrize(
    "note", ["", "Players will receive a Tournament Pass", "Registration begins soon", "Registration begins 31 June"]
)
def test_unreadable_notes_give_none(note):
    assert parse_registration_opening(note, EVENT, TODAY) is None


def test_find_note_strips_markers_and_returns_first_match():
    lines = ["Date: September 5-6, 2026", "*Registration begins 2nd August 9AM(CEST)", "*Registration opens later"]
    assert find_registration_note(lines) == "Registration begins 2nd August 9AM(CEST)"


def test_find_note_none():
    assert find_registration_note(["Venue: Utrecht"]) == ""


@pytest.mark.property
@given(st.text(max_size=80))
def test_never_raises(note):
    result = parse_registration_opening("Registration begins " + note, EVENT, TODAY)
    assert result is None or result.tzinfo is dt.UTC


@pytest.mark.regression
def test_a_coming_opening_without_a_year_or_event_date_is_this_year():
    """Read in November with no event date, "1 December" was taken as last December, so it never alerted."""
    assert parse_registration_opening("Registration begins 1 December", None, dt.date(2026, 11, 2)) == utc(2026, 12, 1)


def test_an_opening_without_a_year_or_event_date_is_the_one_nearest_today():
    assert parse_registration_opening("Registration begins 3 January", None, dt.date(2026, 12, 20)) == utc(2027, 1, 3)
    assert parse_registration_opening("Registration begins 20 December", None, dt.date(2027, 1, 3)) == utc(2026, 12, 20)


def test_a_29_february_without_a_year_or_event_date_lands_on_a_leap_year():
    assert parse_registration_opening("Registration begins 29 February", None, dt.date(2027, 11, 2)) == utc(2028, 2, 29)


OPENS = dt.datetime(2026, 8, 1, 10, tzinfo=dt.UTC)


@pytest.mark.parametrize(
    ("now", "due"),
    [
        (OPENS - dt.timedelta(minutes=31), False),
        (OPENS - dt.timedelta(minutes=30), True),
        (OPENS, True),
        (OPENS + OPENING_GRACE, True),
        (OPENS + OPENING_GRACE + dt.timedelta(seconds=1), False),
    ],
)
def test_an_opening_is_due_from_the_lead_until_the_grace_runs_out(now, due):
    assert opening_due(OPENS, dt.timedelta(minutes=30), now) is due


@pytest.mark.parametrize(
    ("note", "expected"),
    [
        ("Registration begins 5 players, 10 August", utc(2026, 8, 10)),  # "5 players" is not a date
        ("Registration begins 2 August for 16 players at 9AM", utc(2026, 8, 2, 9)),  # a bare number is not a time
        ("Registration begins 2 August 25:61 or 10:30", utc(2026, 8, 2, 10, 30)),  # an impossible time is skipped
    ],
)
def test_words_and_numbers_that_look_like_dates_and_times_are_skipped(note, expected):
    assert parse_registration_opening(note, EVENT, TODAY) == expected
