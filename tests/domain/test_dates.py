#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:17.458383
Revised: 2026/11/15 00:18:22.461879
"""

import datetime as dt

import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.domain import dates, registration
from bounty_board.domain.dates import MONTHS, DateRange, Period, parse_date_range, parse_period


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


@pytest.mark.parametrize(
    ("text", "start", "end"),
    [
        ("January 15-17, 2027​", dt.date(2027, 1, 15), dt.date(2027, 1, 17)),
        ("October 1 – December 31, 2026", dt.date(2026, 10, 1), dt.date(2026, 12, 31)),
        ("Starting August 13, 2026", dt.date(2026, 8, 13), None),
        ("January 2027", dt.date(2027, 1, 1), dt.date(2027, 1, 31)),
        ("August - September 2026", dt.date(2026, 8, 1), dt.date(2026, 9, 30)),
        ("August-September 2026", dt.date(2026, 8, 1), dt.date(2026, 9, 30)),
        ("Sep – Oct, 2026", dt.date(2026, 9, 1), dt.date(2026, 10, 31)),
        ("March 2026 – March 2027", dt.date(2026, 3, 1), dt.date(2027, 3, 31)),
        ("December - January 2027", dt.date(2026, 12, 1), dt.date(2027, 1, 31)),
        ("February 2028", dt.date(2028, 2, 1), dt.date(2028, 2, 29)),
        ("August 2026 onwards", dt.date(2026, 8, 1), None),
        ("October 2026 –", dt.date(2026, 10, 1), None),
    ],
)
def test_parse_period_reads_event_page_periods(text, start, end):
    assert parse_period(text) == Period(start, end)


@pytest.mark.regression
@pytest.mark.parametrize(
    ("text", "start", "end"),
    [
        ("2026 September – October", dt.date(2026, 9, 1), dt.date(2026, 10, 31)),
        ("2027: January", dt.date(2027, 1, 1), dt.date(2027, 1, 31)),
        ("March 2026 – May", dt.date(2026, 3, 1), dt.date(2026, 5, 31)),
    ],
)
def test_a_month_with_no_year_after_it_takes_the_last_one_before_it(text, start, end):
    """A period written year first read as undated, so its page was never reported as ended."""
    assert parse_period(text) == Period(start, end)


@pytest.mark.parametrize("text", ["", "TBA", "2026", "Event Season 2026", "Every weekend"])
def test_parse_period_without_a_month_and_year_gives_none(text):
    assert parse_period(text) is None


def test_period_has_ended_only_after_its_end():
    period = Period(dt.date(2026, 10, 1), dt.date(2026, 10, 31))
    assert not period.has_ended(dt.date(2026, 10, 31))
    assert period.has_ended(dt.date(2026, 11, 1))
    assert not Period(dt.date(2026, 1, 1), None).has_ended(dt.date(2099, 1, 1))


@pytest.mark.property
@given(st.text(max_size=60))
def test_parse_period_never_raises_and_never_ends_before_it_starts(text):
    result = parse_period(text)
    assert result is None or result.end is None or result.start <= result.end


@pytest.mark.regression
@pytest.mark.parametrize("text", ["Sep 0000", "Sep - Oct, 0000", "December - January 0001", "Sep 0000 onwards"])
def test_parse_period_with_a_year_no_date_has_is_unreadable(text):
    """ "Sep 0000" raised ValueError out of ``dt.date`` instead of giving ``None`` like other unreadable text."""
    assert parse_period(text) is None


@pytest.mark.property
@given(st.sampled_from(sorted(MONTHS)), st.integers(0, 9999))
def test_parse_period_of_month_and_any_four_digit_year_never_raises(month, year):
    result = parse_period(f"{month} {year:04d}")
    assert (result is None) == (year == 0)


def test_registration_shares_the_day_and_month_patterns_of_dates():
    assert registration._DAY == dates.DAY_PATTERN and registration._MONTH == dates.MONTH_PATTERN
