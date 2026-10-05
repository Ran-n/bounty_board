#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.529346
Revised: 2026/10/04 16:56:04.102742

Text formatting for the UI. Pure functions, no Flet.
"""

import datetime as dt


def countdown(days: int | None) -> str | None:
    """Badge text for an upcoming event: TODAY / TOMORROW / in Nd; ``None`` when past or undated."""
    if days is None or days < 0:
        return None
    if days == 0:
        return "TODAY"
    if days == 1:
        return "TOMORROW"
    return f"in {days}d"


def relative_time(then: dt.datetime, now: dt.datetime) -> str:
    seconds = int((now - then).total_seconds())
    if seconds < 60:
        return "just now"
    if seconds < 3600:
        return f"{seconds // 60} min ago"
    if seconds < 86400:
        return f"{seconds // 3600} h ago"
    days = seconds // 86400
    return f"{days} d ago" if days < 30 else f"{then.astimezone():%d %b %Y}"


def local_stamp(moment: dt.datetime) -> str:
    return f"{moment.astimezone():%d %b %Y %H:%M}"


def distance_label(km: float | None) -> str | None:
    if km is None:
        return None
    return f"{km:.0f} km" if km >= 10 else f"{km:.1f} km"


def parse_keywords(text: str) -> list[str]:
    seen, out = set(), []
    for part in text.split(","):
        word = part.strip()
        if word and word.casefold() not in seen:
            seen.add(word.casefold())
            out.append(word)
    return out


def parse_bounded_int(text: str, low: int, high: int) -> int | None:
    """Integer within ``[low, high]``, or ``None`` when ``text`` isn't one."""
    try:
        value = int(text.strip())
    except ValueError:
        return None
    return value if low <= value <= high else None
