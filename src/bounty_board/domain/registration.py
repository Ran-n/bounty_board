#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.464191
Revised: 2026/11/15 00:17:51.425904

Registration-opening notes on Regionals pages.

Example on the site: ``*Registration begins 2nd August 9AM(CEST)``. The note
rarely names a year, so it is inferred as the latest year that still puts the
opening on or before the event itself.
"""

import datetime as dt
import re

from bounty_board.domain.dates import DAY_PATTERN, MONTH_PATTERN, MONTHS

NOTE_PATTERN = re.compile(r"registration\s+(?:begins|opens|starts|will\s+(?:open|begin|start))", re.I)

TIMEZONE_OFFSETS = {
    "UTC": 0,
    "GMT": 0,
    "WET": 0,
    "WEST": 1,
    "BST": 1,
    "CET": 1,
    "CEST": 2,
    "EET": 2,
    "EEST": 3,
    "EST": -5,
    "EDT": -4,
    "CST": -6,
    "CDT": -5,
    "MST": -7,
    "MDT": -6,
    "PST": -8,
    "PDT": -7,
    "AEST": 10,
    "AEDT": 11,
    "ACST": 9.5,
    "AWST": 8,
    "NZST": 12,
    "NZDT": 13,
    "JST": 9,
    "KST": 9,
    "SGT": 8,
    "BRT": -3,
}

_DAY, _MONTH = DAY_PATTERN, MONTH_PATTERN
_DATE_DAY_FIRST = re.compile(rf"{_DAY}\s+(?:of\s+)?{_MONTH}(?:,?\s+(\d{{4}}))?")
_DATE_MONTH_FIRST = re.compile(rf"{_MONTH}\s+{_DAY}(?:,?\s+(\d{{4}}))?")
_TIME = re.compile(r"(\d{1,2})(?::(\d{2}))?\s*(am|pm)?", re.I)
_ZONE = re.compile(r"\b([A-Z]{2,5})\b")


def find_registration_note(lines: list[str]) -> str:
    """Return the first line that announces when registration opens, without leading markers."""
    for line in lines:
        if NOTE_PATTERN.search(line):
            return line.lstrip("*※・ ").strip()
    return ""


OPENING_GRACE = dt.timedelta(hours=12)
"""A registration-opening alert is still sent this late (the PC was off at the time)."""


def opening_due(opens: dt.datetime, lead: dt.timedelta, now: dt.datetime) -> bool:
    """Whether a registration opening at ``opens`` is to be announced ``now``: from ``lead`` before it until
    ``OPENING_GRACE`` after it."""
    return opens - lead <= now <= opens + OPENING_GRACE


def parse_registration_opening(note: str, event_start: dt.date | None, today: dt.date) -> dt.datetime | None:
    """Opening moment as an aware UTC datetime, or ``None`` when the note can't be read.

    Without a time the opening is taken as 00:00; without a time zone, as UTC.
    """
    m = NOTE_PATTERN.search(note)
    if not m:
        return None
    rest = note[m.end() :]
    found = _find_date(rest)
    if found is None:
        return None
    month, day, year, date_start, date_end = found
    before, after = rest[:date_start], rest[date_end:]  # "2nd August 9AM (CEST)", else "9AM CEST on 2 August"
    time_of_day = _find_time(after) or _find_time(before) or dt.time(0, 0)
    offset = next((o for o in (_find_offset(after), _find_offset(before)) if o is not None), 0)
    try:
        if year is None:
            year = _likely_year(month, day, event_start, today)
        local = dt.datetime.combine(dt.date(year, month, day), time_of_day)
        return (local - dt.timedelta(hours=offset)).replace(tzinfo=dt.UTC)
    except (ValueError, OverflowError):
        return None


def _likely_year(month: int, day: int, event_start: dt.date | None, today: dt.date) -> int:
    """The year of a date given without one: the latest that keeps it on or before the event; with no event date,
    the one nearest ``today`` (a note read in November about "1 December" means this December, not last)."""
    if event_start is not None:
        year = event_start.year
        return year - 1 if dt.date(year, month, day) > event_start else year
    years = [y for y in (today.year - 1, today.year, today.year + 1) if _valid(y, month, day)]
    return min(years, key=lambda y: abs(dt.date(y, month, day) - today), default=today.year)


def _valid(year: int, month: int, day: int) -> bool:
    try:
        dt.date(year, month, day)
    except ValueError:
        return False
    return True


def _find_date(text: str) -> tuple[int, int, int | None, int, int] | None:
    candidates = []
    for pattern, day_first in ((_DATE_DAY_FIRST, True), (_DATE_MONTH_FIRST, False)):
        for m in pattern.finditer(text):
            day, month, year = (
                (m.group(1), m.group(2), m.group(3)) if day_first else (m.group(2), m.group(1), m.group(3))
            )
            number = MONTHS.get(month.lower())
            if number is not None:
                candidates.append((m.start(), number, int(day), int(year) if year else None, m.end()))
                break
    if not candidates:
        return None
    start, month, day, year, end = min(candidates)
    return month, day, year, start, end


def _find_time(text: str) -> dt.time | None:
    for m in _TIME.finditer(text):
        hour, minute, meridiem = int(m.group(1)), int(m.group(2) or 0), (m.group(3) or "").lower()
        if not meridiem and m.group(2) is None:
            continue  # a bare number isn't a time
        if meridiem == "pm" and hour < 12:
            hour += 12
        elif meridiem == "am" and hour == 12:
            hour = 0
        if 0 <= hour < 24 and 0 <= minute < 60:
            return dt.time(hour, minute)
    return None


def _find_offset(text: str) -> float | None:
    for m in _ZONE.finditer(text):
        if m.group(1) in TIMEZONE_OFFSETS:
            return TIMEZONE_OFFSETS[m.group(1)]
    return None
