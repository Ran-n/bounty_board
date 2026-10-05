#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.096310
Revised: 2026/10/04 16:56:02.450606

Parse the free-text dates the official site uses into date ranges.

Seen in the wild: ``November 28-29, 2026``, ``August 15-16 2026`` (no comma),
``September 12, 2026``. Cross-month ranges (``November 30 - December 1, 2026``)
and day-first forms (``28-29 November 2026``) are accepted too. Anything else
(``December 2026 onwards``) yields ``None``: the caller shows the raw text.
"""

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

_DAY = r"(\d{1,2})(?:st|nd|rd|th)?"
_MONTH = r"([A-Za-z]{3,9})\.?"
_DASH = r"\s*[-–—~]\s*"
_MONTH_FIRST = re.compile(rf"{_MONTH}\s+{_DAY}(?:{_DASH}(?:{_MONTH}\s+)?{_DAY})?,?\s+(\d{{4}})")
_DAY_FIRST = re.compile(rf"{_DAY}(?:\s+{_MONTH})?(?:{_DASH}{_DAY})?\s+{_MONTH},?\s+(\d{{4}})")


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
