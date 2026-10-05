#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.240625
Revised: 2026/10/05 11:14:42.509886

Domain value objects scraped from the official events site.

Pure data, no I/O. ``EventPage`` is one card on /events/; ``Regional`` is one
tournament listed with a date and venue on a tournament page. The name is
historical: besides Regionals, Treasure Cup and Extra Grand Battle pages list
their venues the same way. Which kind it is comes from the page title
(``tournament_type``), so it is never stored twice.
"""

from dataclasses import dataclass

REGIONAL = "Regional"
TOURNAMENT_TYPES = (REGIONAL, "Treasure Cup", "Extra Grand Battle")
"""Known kinds, in display order. Anything else is shown as ``OTHER_TOURNAMENT``."""
OTHER_TOURNAMENT = "Tournament"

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


def tournament_type(page_title: str) -> str:
    """Kind of the tournaments a page lists, from its title ("Treasure Cup December 2026" → "Treasure Cup")."""
    title = page_title.casefold()
    for kind in TOURNAMENT_TYPES:
        if kind.casefold() in title:
            return kind
    return OTHER_TOURNAMENT
