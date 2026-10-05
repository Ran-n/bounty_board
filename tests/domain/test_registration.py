#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:18.195463
Revised: 2026/10/04 16:56:06.129922
"""

import datetime as dt

import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.domain.registration import find_registration_note, parse_registration_opening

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
