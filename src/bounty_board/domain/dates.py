#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.096310
Revised: 2026/11/02 08:41:01.861176

Parse the free-text dates the official site uses into date ranges.

Seen in the wild: ``November 28-29, 2026``, ``August 15-16 2026`` (no comma),
``September 12, 2026``. Cross-month ranges (``November 30 - December 1, 2026``)
and day-first forms (``28-29 November 2026``) are accepted too. Anything else
(``December 2026 onwards``) yields ``None``: the caller shows the raw text.

Event pages give looser periods: ``January 2027``, ``Sep – Oct, 2026``,
``August 2026 onwards``, ``October 2026 –``, ``Starting August 13, 2026``.
``parse_period`` reads those too, to the month when no day is given, with an
open end when the period runs on ("onwards", "starting", a trailing dash).
"""

import calendar
import datetime as dt
import re
from dataclasses import dataclass

MONTHS = {
    name: number
    for number, names in enumerate(
        [
            ("january", "jan"),
            ("february", "feb"),
            ("march", "mar"),
            ("april", "apr"),
            ("may",),
            ("june", "jun"),
            ("july", "jul"),
            ("august", "aug"),
            ("september", "sep", "sept"),
            ("october", "oct"),
            ("november", "nov"),
            ("december", "dec"),
        ],
        start=1,
    )
    for name in names
}

DAY_PATTERN = r"(\d{1,2})(?:st|nd|rd|th)?"
MONTH_PATTERN = r"([A-Za-z]{3,9})\.?"
"""Regex source for a day ("2nd") and a month name ("Sep."), one capture group each; shared with registration."""
_DAY, _MONTH = DAY_PATTERN, MONTH_PATTERN
_DASH = r"\s*[-–—~]\s*"
_MONTH_FIRST = re.compile(rf"{_MONTH}\s+{_DAY}(?:{_DASH}(?:{_MONTH}\s+)?{_DAY})?,?\s+(\d{{4}})")
_DAY_FIRST = re.compile(rf"{_DAY}(?:\s+{_MONTH})?(?:{_DASH}{_DAY})?\s+{_MONTH},?\s+(\d{{4}})")
ZERO_WIDTH_SPACE = chr(0x200B)
"""The site pads some periods with it ("January 15-17, 2027" + U+200B)."""
_MONTH_OR_YEAR = re.compile(r"\b([A-Za-z]{3,9})\b\.?|\b(\d{4})\b")
_OPEN_END = re.compile(r"\b(?:onwards?|starting)\b|[-–—~]\s*$", re.I)


@dataclass(frozen=True, slots=True)
class DateRange:
    start: dt.date
    end: dt.date

    @property
    def days(self) -> int:
        return (self.end - self.start).days + 1


def parse_date_range(text: str) -> DateRange | None:
    return _month_first(text) or _day_first(text)


def _month_first(text: str) -> DateRange | None:
    m = _MONTH_FIRST.search(text)
    if not m:
        return None
    month1, day1, month2, day2, year = m.groups()
    return _build(int(year), month1, day1, month2 or month1, day2 or day1)


def _day_first(text: str) -> DateRange | None:
    m = _DAY_FIRST.search(text)
    if not m:
        return None
    day1, month1, day2, month2, year = m.groups()
    return _build(int(year), month1 or month2, day1, month2, day2 or day1)


def _build(year: int, month1: str, day1: str, month2: str, day2: str) -> DateRange | None:
    m1, m2 = MONTHS.get(month1.lower()), MONTHS.get(month2.lower())
    if m1 is None or m2 is None:
        return None
    try:
        # A range like "December 30 - January 2, 2027" names only the end year.
        start = dt.date(year - 1 if m2 < m1 else year, m1, int(day1))
        end = dt.date(year, m2, int(day2))
    except ValueError:
        return None
    if end < start:
        return None
    return DateRange(start, end)


@dataclass(frozen=True, slots=True)
class Period:
    """When an event page's events run; ``end`` is ``None`` when the page gives no end ("onwards")."""

    start: dt.date
    end: dt.date | None

    def has_ended(self, today: dt.date) -> bool:
        return self.end is not None and self.end < today


def parse_period(text: str) -> Period | None:
    """The period an event page states, to the day when it names days, else to the month."""
    text = text.replace(ZERO_WIDTH_SPACE, "").strip()
    open_end = bool(_OPEN_END.search(text))
    days = parse_date_range(text)
    if days is not None:
        return Period(days.start, None if open_end else days.end)
    months = _months(text)
    if not months:
        return None
    (y1, m1), (y2, m2) = months[0], months[-1]
    try:
        end = None if open_end else dt.date(y2, m2, calendar.monthrange(y2, m2)[1])
        return Period(dt.date(y1, m1, 1), end)
    except ValueError:  # a year no date can have ("Sep 0000"): as unreadable as any other text
        return None


def _months(text: str) -> list[tuple[int, int]]:
    """Each month named, in order, as (year, month). A month without its own year takes the next year named, or
    the year before it when it comes later in the year than the month after it ("December - January 2027"); with
    no year after it, the last one before it. No year at all: nothing."""
    named: list[tuple[int | None, int]] = []
    for m in _MONTH_OR_YEAR.finditer(text):
        word, year = m.groups()
        if year is not None:
            named = _with_year(named, int(year))
        elif (month := MONTHS.get(word.lower())) is not None:
            named.append((None, month))
    known = [y for y, _ in named if y is not None]
    if not known:
        return []
    return [(known[-1] if y is None else y, mo) for y, mo in named]


def _with_year(named: list[tuple[int | None, int]], year: int) -> list[tuple[int | None, int]]:
    out = list(named)
    following = (year, 13)
    for i in range(len(out) - 1, -1, -1):
        y, mo = out[i]
        if y is not None:
            break
        y = following[0] - 1 if mo > following[1] else following[0]
        out[i] = following = (y, mo)
    return out
