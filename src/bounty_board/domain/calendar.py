#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.024316
Revised: 2026/11/02 08:41:01.754473

iCalendar (RFC 5545) export of Regionals as all-day events.
"""

import datetime as dt
from collections.abc import Iterable
from dataclasses import dataclass

PRODID = "-//bounty_board//events//EN"
_MAX_OCTETS = 75


@dataclass(frozen=True, slots=True)
class CalendarEntry:
    uid: str
    start: dt.date
    end: dt.date
    summary: str
    location: str
    description: str
    url: str


def build_calendar(entries: Iterable[CalendarEntry], stamp: dt.datetime) -> str:
    stamp_text = stamp.astimezone(dt.UTC).strftime("%Y%m%dT%H%M%SZ")
    lines = ["BEGIN:VCALENDAR", "VERSION:2.0", f"PRODID:{PRODID}", "CALSCALE:GREGORIAN"]
    for entry in entries:
        lines += [
            "BEGIN:VEVENT",
            f"UID:{escape(entry.uid)}",
            f"DTSTAMP:{stamp_text}",
            f"DTSTART;VALUE=DATE:{entry.start:%Y%m%d}",
            # DTEND is exclusive for all-day events.
            f"DTEND;VALUE=DATE:{entry.end + dt.timedelta(days=1):%Y%m%d}",
            f"SUMMARY:{escape(entry.summary)}",
            f"LOCATION:{escape(entry.location)}",
            f"DESCRIPTION:{escape(entry.description)}",
            f"URL:{uri(entry.url)}",
            "END:VEVENT",
        ]
    lines.append("END:VCALENDAR")
    return "".join(fold(line) + "\r\n" for line in lines)


def escape(text: str) -> str:
    """An RFC 5545 TEXT value: backslash, semicolon and comma escaped, every line break (CRLF, CR, LF) as ``\\n``."""
    return (
        text
        .replace("\\", "\\\\")
        .replace(";", "\\;")
        .replace(",", "\\,")
        .replace("\r\n", "\\n")
        .replace("\r", "\\n")
        .replace("\n", "\\n")
    )


def uri(text: str) -> str:
    """A URI value: it has no escaping, so spaces and control characters (a stray CR or LF would end the content
    line) are percent-encoded."""
    return "".join("".join(f"%{b:02X}" for b in ch.encode()) if ch <= " " or ch == "\x7f" else ch for ch in text)


def fold(line: str) -> str:
    """Split a content line into 75-octet chunks without breaking UTF-8 sequences."""
    out, current, size = [], "", 0
    for char in line:
        width = len(char.encode("utf-8"))
        limit = _MAX_OCTETS if not out else _MAX_OCTETS - 1  # continuation lines start with a space
        if size + width > limit:
            out.append(current)
            current, size = "", 0
        current += char
        size += width
    out.append(current)
    return "\r\n ".join(out)
