#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:18.417807
Revised: 2026/11/01 17:05:23.658481
"""

import datetime as dt

import pytest

from bounty_board.domain.pricing import Money, TicketPrice
from bounty_board.ui.formatting import (
    countdown,
    distance_label,
    parse_bounded_int,
    parse_keywords,
    price_note,
    relative_time,
)

NOW = dt.datetime(2026, 10, 4, 12, tzinfo=dt.UTC)


@pytest.mark.parametrize(("days", "text"), [(None, None), (-1, None), (0, "TODAY"), (1, "TOMORROW"), (9, "in 9d")])
def test_countdown(days, text):
    assert countdown(days) == text


@pytest.mark.parametrize(
    ("delta", "text"),
    [
        (dt.timedelta(seconds=5), "just now"),
        (dt.timedelta(minutes=5), "5 min ago"),
        (dt.timedelta(hours=3), "3 h ago"),
        (dt.timedelta(days=2), "2 d ago"),
    ],
)
def test_relative_time(delta, text):
    assert relative_time(NOW - delta, NOW) == text


def test_relative_time_old_shows_date():
    assert relative_time(NOW - dt.timedelta(days=90), NOW).endswith("2026")


def test_distance_label():
    assert distance_label(None) is None
    assert distance_label(3.14) == "3.1 km"
    assert distance_label(312.6) == "313 km"


def test_parse_keywords_trims_and_dedupes():
    assert parse_keywords(" fest, Treasure ,, FEST,regional") == ["fest", "Treasure", "regional"]
    assert parse_keywords("") == []


@pytest.mark.parametrize(("text", "value"), [("14", 14), (" 0 ", 0), ("91", None), ("-1", None), ("x", None)])
def test_parse_bounded_int(text, value):
    assert parse_bounded_int(text, 0, 90) == value


def test_price_note_says_where_a_price_came_from():
    checked = dt.datetime(2026, 10, 5, 12, 0, tzinfo=dt.UTC)
    assert price_note(None) == "Ticket page not read yet"
    assert price_note(TicketPrice(None, checked)).startswith("No price shown on the ticket page (checked ")
    assert price_note(TicketPrice(Money(3800, "EUR"), checked)).startswith("From the ticket page, checked ")
