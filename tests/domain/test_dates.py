#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:17.458383
Revised: 2026/10/04 16:56:05.756566
"""

import datetime as dt

import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.domain.dates import DateRange, parse_date_range


@pytest.mark.parametrize(
    ("text", "start", "end"),
    [
        ("November 28-29, 2026", dt.date(2026, 11, 28), dt.date(2026, 11, 29)),
        ("August 15-16 2026", dt.date(2026, 8, 15), dt.date(2026, 8, 16)),
        ("September 12, 2026", dt.date(2026, 9, 12), dt.date(2026, 9, 12)),
        ("Sept 5–6, 2026", dt.date(2026, 9, 5), dt.date(2026, 9, 6)),
        ("November 30 - December 1, 2026", dt.date(2026, 11, 30), dt.date(2026, 12, 1)),
        ("December 30 - January 2, 2027", dt.date(2026, 12, 30), dt.date(2027, 1, 2)),
        ("28-29 November 2026", dt.date(2026, 11, 28), dt.date(2026, 11, 29)),
        ("30 November - 1 December 2026", dt.date(2026, 11, 30), dt.date(2026, 12, 1)),
        ("Date: August 1st, 2026", dt.date(2026, 8, 1), dt.date(2026, 8, 1)),
    ],
)
def test_parses_site_formats(text, start, end):
    assert parse_date_range(text) == DateRange(start, end)


@pytest.mark.parametrize(
    "text",
    [
        "December 2026 onwards",
        "Sep – Oct, 2026",
        "",
        "TBA",
        "February 30, 2026",
        "Smarch 3, 2026",
        "November 29-28, 2026",
    ],
)
def test_unparseable_or_invalid_gives_none(text):
    assert parse_date_range(text) is None


def test_days_counts_both_ends():
    assert DateRange(dt.date(2026, 11, 28), dt.date(2026, 11, 29)).days == 2
    assert DateRange(dt.date(2026, 1, 1), dt.date(2026, 1, 1)).days == 1


@pytest.mark.property
@given(st.dates(min_value=dt.date(2000, 1, 1), max_value=dt.date(2099, 12, 1)), st.integers(0, 3))
def test_formatted_ranges_round_trip(start, extra_days):
    end = start + dt.timedelta(days=extra_days)
    if end.month != start.month:
        text = f"{start:%B} {start.day} - {end:%B} {end.day}, {end.year}"
    elif extra_days:
        text = f"{start:%B} {start.day}-{end.day}, {start.year}"
    else:
        text = f"{start:%B} {start.day}, {start.year}"
    assert parse_date_range(text) == DateRange(start, end)


@pytest.mark.property
@given(st.text(max_size=60))
def test_never_raises_on_arbitrary_text(text):
    result = parse_date_range(text)
    assert result is None or result.start <= result.end
