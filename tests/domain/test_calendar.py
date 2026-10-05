#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:17.301642
Revised: 2026/10/04 16:56:05.679574
"""

import datetime as dt

from bounty_board.domain.calendar import CalendarEntry, build_calendar, escape, fold

STAMP = dt.datetime(2026, 10, 4, 12, 0, tzinfo=dt.UTC)


def entry(**overrides) -> CalendarEntry:
    values = {
        "uid": "regional-1@bounty_board",
        "start": dt.date(2026, 11, 28),
        "end": dt.date(2026, 11, 29),
        "summary": "OPTCG Regional - Elx, Spain",
        "location": "IFA, N-340, Elx, Spain",
        "description": "Organizer: Victory Road\nRegistration: https://x.test",
        "url": "https://x.test",
    }
    return CalendarEntry(**(values | overrides))


def test_all_day_event_with_exclusive_end():
    text = build_calendar([entry()], STAMP)
    assert "DTSTART;VALUE=DATE:20261128\r\n" in text
    assert "DTEND;VALUE=DATE:20261130\r\n" in text
    assert "DTSTAMP:20261004T120000Z\r\n" in text
    assert text.startswith("BEGIN:VCALENDAR\r\n") and text.endswith("END:VCALENDAR\r\n")


def test_text_values_are_escaped():
    text = build_calendar([entry()], STAMP)
    assert "LOCATION:IFA\\, N-340\\, Elx\\, Spain" in text
    assert "DESCRIPTION:Organizer: Victory Road\\nRegistration: https://x.test" in text


def test_empty_calendar_is_valid():
    assert build_calendar([], STAMP).count("BEGIN:VEVENT") == 0


def test_escape_specials():
    assert escape("a;b,c\\d\ne") == "a\\;b\\,c\\\\d\\ne"


def test_fold_keeps_lines_within_75_octets_and_utf8_intact():
    line = "SUMMARY:" + "Alfândega " * 20
    folded = fold(line)
    parts = folded.split("\r\n ")
    assert all(len(p.encode("utf-8")) <= 75 for p in parts)
    assert "".join(parts) == line


def test_short_line_unchanged():
    assert fold("VERSION:2.0") == "VERSION:2.0"
