#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:17.301642
Revised: 2026/11/15 00:18:22.128364
"""

import datetime as dt
from pathlib import Path

import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.domain.calendar import CalendarEntry, build_calendar, escape, fold, uri

STAMP = dt.datetime(2026, 10, 4, 12, 0, tzinfo=dt.UTC)


def entry(**overrides) -> CalendarEntry:
    values = {
        "uid": "regional-1@bounty_board",
        "start": dt.date(2026, 11, 28),
        "end": dt.date(2026, 11, 29),
        "summary": "Regional - Elx, Spain",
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


@pytest.mark.regression
@pytest.mark.parametrize("text", ["a\rb", "a\r\nb", "a\nb"])
def test_every_line_break_style_is_escaped_to_backslash_n(text):
    """A lone CR passed through raw and ended the content line in the middle of a value."""
    assert escape(text) == "a\\nb"


@pytest.mark.regression
def test_uid_is_escaped_and_url_cannot_break_the_line():
    """UID is a TEXT value (escaped) and URL a URI value, so neither may carry a raw CR or LF into the file."""
    text = build_calendar([entry(uid="a,b;c\r\nX:evil", url="https://x.test/a b\r\nX:evil")], STAMP)
    assert "UID:a\\,b\\;c\\nX:evil\r\n" in text
    assert "URL:https://x.test/a%20b%0D%0AX:evil\r\n" in text
    assert "\r\nX:evil" not in text


def test_uri_keeps_a_normal_url_and_encodes_controls_and_spaces():
    assert uri("https://x.test/p?q=1&r=é") == "https://x.test/p?q=1&r=é"
    assert uri("a b\tc\x7f") == "a%20b%09c%7F"


@pytest.mark.property
@given(st.text(max_size=200))
def test_escape_never_leaves_a_raw_line_break(text):
    assert not {"\r", "\n"} & set(escape(text))


@pytest.mark.property
@given(st.text(max_size=200))
def test_a_calendar_of_any_text_has_only_crlf_line_ends_and_no_injected_lines(text):
    out = build_calendar([entry(summary=text, location=text, description=text, uid=text, url=text)], STAMP)
    lines = out.replace("\r\n ", "").split("\r\n")
    assert lines[-1] == "" and all("\r" not in line and "\n" not in line for line in lines)
    assert [line.split(":")[0].split(";")[0] for line in lines[:-1]].count("BEGIN") == 2


GOLDEN = Path(__file__).parent / "golden" / "calendar.ics"


def golden_entries() -> list[CalendarEntry]:
    """Fixed entries covering what the file format has to carry: escapes, a folded UTF-8 line, a one-day event."""
    return [
        entry(),
        entry(
            uid="regional-2@bounty_board",
            start=dt.date(2027, 1, 9),
            end=dt.date(2027, 1, 9),
            summary="Treasure Cup - Alfândega do Porto; Centro de Congressos, Porto, Portugal (second weekend)",
            location="Rua Nova da Alfândega, 4050-430 Porto",
            description="",
            url="https://x.test/a b",
        ),
    ]


def test_the_exported_file_is_the_checked_in_one():
    """Calendar apps keep what they imported: the file's shape must not drift between versions unnoticed."""
    assert build_calendar(golden_entries(), STAMP).encode("utf-8") == GOLDEN.read_bytes()


def test_the_checked_in_file_is_a_well_formed_calendar():
    lines = GOLDEN.read_bytes().decode("utf-8").split("\r\n")
    assert lines[0] == "BEGIN:VCALENDAR" and lines[-2:] == ["END:VCALENDAR", ""]
    assert all(len(line.encode("utf-8")) <= 75 for line in lines)
    unfolded = "\r\n".join(lines).replace("\r\n ", "").split("\r\n")
    assert unfolded.count("BEGIN:VEVENT") == unfolded.count("END:VEVENT") == 2
    assert "DTSTART;VALUE=DATE:20270109" in unfolded and "DTEND;VALUE=DATE:20270110" in unfolded
    assert "URL:https://x.test/a%20b" in unfolded
