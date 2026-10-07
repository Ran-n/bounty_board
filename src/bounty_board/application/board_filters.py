#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.000879
Revised: 2026/10/07 16:17:24.763700

Filtering and grouping of Regionals for display. Pure functions.
"""

import datetime as dt
from dataclasses import dataclass, field
from itertools import groupby

from bounty_board.application.board import RegionalView
from bounty_board.i18n import format_date, t


@dataclass(frozen=True, slots=True)
class RegionalFilter:
    regions: frozenset[str] = field(default_factory=frozenset)
    """Regions to show; empty means all."""
    query: str = ""
    types: frozenset[str] = field(default_factory=frozenset)
    """Tournament types to show (Regional, Treasure Cup, ...); empty means all."""
    show_past: bool = False
    show_removed: bool = False
    max_distance_km: int | None = None
    """Only venues this close to home; ``None`` or 0 disables the limit (and keeps unlocated venues)."""
    going: frozenset[int] | None = None
    """Only tournaments one of these players is going to; ``None`` disables the limit."""


def filter_regionals(views: list[RegionalView], f: RegionalFilter, today: dt.date) -> list[RegionalView]:
    needle = f.query.strip().casefold()
    kept = []
    for v in views:
        r = v.regional
        if f.regions and r.region not in f.regions:
            continue
        if f.types and v.tournament not in f.types:
            continue
        if not f.show_past and v.is_past(today):
            continue
        if not f.show_removed and v.removed_at is not None:
            continue
        if f.max_distance_km and (v.distance_km is None or v.distance_km > f.max_distance_km):
            continue
        if f.going is not None and not v.going & f.going:
            continue
        if needle and needle not in f"{v.tournament} {r.region} {r.organizer} {r.venue} {r.date_text}".casefold():
            continue
        kept.append(v)
    return sorted(kept, key=_sort_key)


def group_by_month(views: list[RegionalView]) -> list[tuple[str, list[RegionalView]]]:
    """Consecutive month groups, labelled like "November 2026" in the language in use; undated events last."""
    return [(label, list(items)) for label, items in groupby(sorted(views, key=_sort_key), key=_month_label)]


def _sort_key(v: RegionalView) -> tuple[int, dt.date, int]:
    return (0, v.span.start, v.id) if v.span else (1, dt.date.max, v.id)


def _month_label(v: RegionalView) -> str:
    return format_date(v.span.start, "month_year") if v.span else undated_label()


def undated_label() -> str:
    """Heading of the group of tournaments without a date yet."""
    return t("board.undated")


def group_by_place(views: list[RegionalView]) -> list[list[RegionalView]]:
    """Located views grouped by venue position (to about 10 m), in input order; unlocated ones are left out."""
    groups: dict[tuple[float, float], list[RegionalView]] = {}
    for v in views:
        if v.coordinates is not None:
            key = (round(v.coordinates.latitude, 4), round(v.coordinates.longitude, 4))
            groups.setdefault(key, []).append(v)
    return list(groups.values())
