#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.240625
Revised: 2026/10/04 16:56:02.596270

Domain value objects scraped from the official events site.

Pure data, no I/O. ``EventPage`` is one card on /events/; ``Regional`` is one
tournament listed on a Regionals page.
"""

from dataclasses import dataclass

REGIONAL_FIELDS = ("region", "date_text", "venue", "link", "registration_note")
"""Regional fields whose changes are tracked and reported."""

PAGE_FIELDS = ("title", "kind", "period")
"""Event page fields whose changes are tracked and reported."""


@dataclass(frozen=True, slots=True)
class EventPage:
    url: str
    title: str
    kind: str
    period: str


@dataclass(frozen=True, slots=True)
class Regional:
    page_url: str
    region: str
    organizer: str
    date_text: str
    venue: str
    link: str
    registration_note: str = ""


@dataclass(frozen=True, slots=True)
class FieldChange:
    field: str
    old: str
    new: str


def normalize(value: str) -> str:
    """Comparison form: case-folded, single-spaced. Never stored, only compared."""
    return " ".join(value.split()).casefold()


def city_of(venue: str) -> str:
    """Best-effort "City, Country" from a venue address.

    Takes the last two comma-separated parts after dropping postal codes and
    house numbers (any word with a digit) and the state codes they leave
    behind ("IN 46225" → nothing). Short parts without digits ("UK") stay.
    """
    parts = []
    for part in venue.split(","):
        words = part.strip().rstrip(".").split()
        kept = [w for w in words if not any(ch.isdigit() for ch in w)]
        cleaned = " ".join(kept)
        if cleaned and (len(kept) == len(words) or len(cleaned) > 2):
            parts.append(cleaned)
    return ", ".join(parts[-2:]) if parts else venue.strip()
