#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/15 21:50:46.467175
Revised: 2026/11/15 21:53:59.784000

Store event types (Store Tournament, Pre-release, Heroines Battle, ...), read from a series title.

A title none of ``STORE_EVENT_KINDS`` matches is its own type, named from the title without its dates and tags;
alerts and settings list those under "Other". When a type joins ``STORE_EVENT_KINDS``, saved settings that
alerted for "Other" keep alerting for it (``upgrade_alert_kinds``).
"""

import re
from collections.abc import Iterable
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from bounty_board.domain.store_events import StoreEvent

STORE_EVENT_KINDS: tuple[tuple[str, tuple[str, ...]], ...] = (
    ("Store Tournament", ("store tournament", "standard battle")),
    ("Store Championship", ("store championship",)),
    ("Pre-release", ("pre-release", "prerelease", "pre release")),
    ("Release Event", ("release event", "launch event")),
    ("Pirates Party", ("pirates party",)),
    ("Heroines Battle", ("heroines battle",)),
    ("Extra Grand Battle", ("extra grand battle",)),
    ("Treasure Cup", ("treasure cup",)),
)
"""Event types in display order, each with the words that give it away in a series title (first match wins)."""
OTHER_KIND = "Other"
"""Type of a series none of ``STORE_EVENT_KINDS`` matches and whose title names nothing once dates are gone.

In the alert settings it also stands for every type named from its own title."""
ALL_STORE_EVENT_KINDS = (*(kind for kind, _ in STORE_EVENT_KINDS), OTHER_KIND)
"""Every store event type the alert settings list, in display order, "Other" last."""

_MONTH = (
    r"january|february|march|april|may|june|july|august|september|october|november|december"
    r"|jan|feb|mar|apr|jun|jul|aug|sept|sep|oct|nov|dec"
)
_TITLE_NOISE = re.compile(
    r"\[[^\]]*\]|\([^)]*\)"  # [October 2026], [Official Shop], (Season 2), [EU]
    r"|\b(?:19|20)\d{2}\b|\bvol\.?\s*\d+\b"  # 2026, Vol.3
    rf"|\b(?:{_MONTH})\b(?:\s*[-–]\s*\b(?:{_MONTH})\b)?"  # October, Oct-Dec, September-October
    r"|\bone piece card game\b|\bOP\b|\bfor stores?\b",
    re.IGNORECASE,
)
_TITLE_EDGES = " -–:|·,."


def store_event_kind(series: str) -> str:
    """Event type of a series title, e.g. "Pirates Party 2026 Vol.3" → "Pirates Party".

    A title none of ``STORE_EVENT_KINDS`` matches is its own type, named by
    the title without its dates and tags ("Girls Cup 2026 Vol.1" → "Girls
    Cup"), so a new kind of event shows by name instead of as "Other".
    """
    text = series.casefold()
    known = next((kind for kind, words in STORE_EVENT_KINDS if any(w in text for w in words)), None)
    if known is not None:
        return known
    named = " ".join(_TITLE_NOISE.sub(" ", series).split()).strip(_TITLE_EDGES)
    return named or OTHER_KIND


def alert_kind(kind: str) -> str:
    """The type as the alert settings list it: a type named from its own title counts as "Other"."""
    return kind if kind in ALL_STORE_EVENT_KINDS else OTHER_KIND


def store_event_kinds(events: Iterable["StoreEvent"]) -> list[str]:
    """Types present among ``events``: the known ones in display order, then the named ones A-Z, "Other" last."""
    present = {e.kind for e in events}
    known = [k for k, _ in STORE_EVENT_KINDS if k in present]
    named = sorted(present - set(ALL_STORE_EVENT_KINDS), key=str.casefold)
    return known + named + ([OTHER_KIND] if OTHER_KIND in present else [])


KINDS_KNOWN_UNTIL_0_18 = (
    "Store Tournament",
    "Store Championship",
    "Pre-release",
    "Release Event",
    "Pirates Party",
    "Extra Grand Battle",
    "Treasure Cup",
    OTHER_KIND,
)
"""The types settings saved by 0.18.0 and before knew; those files don't say which (``known_kinds`` came later)."""


def upgrade_alert_kinds(alert_kinds: list[str], known: Iterable[str]) -> list[str]:
    """``alert_kinds`` saved when the app knew only the types ``known``: each type learnt since then alerted under
    "Other" until now, so it is ticked exactly when "Other" is. Display order; unknown names kept at the end."""
    chosen = set(alert_kinds)
    if OTHER_KIND in chosen:
        chosen |= set(ALL_STORE_EVENT_KINDS) - set(known)
    return [k for k in ALL_STORE_EVENT_KINDS if k in chosen] + [
        k for k in alert_kinds if k not in ALL_STORE_EVENT_KINDS
    ]
