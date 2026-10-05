#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.000879
Revised: 2026/10/04 16:56:01.201536

Filtering and grouping of Regionals for display. Pure functions.
"""

import datetime as dt
from dataclasses import dataclass, field
from itertools import groupby

from bounty_board.application.board import RegionalView

UNDATED = "Date TBA"


@dataclass(frozen=True, slots=True)
class RegionalFilter:
    regions: frozenset[str] = field(default_factory=frozenset)
    """Regions to show; empty means all."""
    query: str = ""
    show_past: bool = False
    show_removed: bool = False
    max_distance_km: int | None = None
    """Only venues this close to home; ``None`` or 0 disables the limit (and keeps unlocated venues)."""


def filter_regionals(views: list[RegionalView], f: RegionalFilter, today: dt.date) -> list[RegionalView]:
    needle = f.query.strip().casefold()
    kept = []
    for v in views:
        r = v.regional
        if f.regions and r.region not in f.regions:
            continue
        if not f.show_past and v.is_past(today):
            continue
        if not f.show_removed and v.removed_at is not None:
            continue
        if f.max_distance_km and (v.distance_km is None or v.distance_km > f.max_distance_km):
            continue
        if needle and needle not in f"{r.region} {r.organizer} {r.venue} {r.date_text}".casefold():
            continue
        kept.append(v)
    return sorted(kept, key=_sort_key)


def group_by_month(views: list[RegionalView]) -> list[tuple[str, list[RegionalView]]]:
    """Consecutive month groups, labelled like "November 2026"; undated events last."""
    return [(label, list(items)) for label, items in groupby(sorted(views, key=_sort_key), key=_month_label)]


def _sort_key(v: RegionalView) -> tuple[int, dt.date, int]:
    return (0, v.span.start, v.id) if v.span else (1, dt.date.max, v.id)


def _month_label(v: RegionalView) -> str:
    return f"{v.span.start:%B %Y}" if v.span else UNDATED
