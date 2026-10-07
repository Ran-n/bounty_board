#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.853690
Revised: 2026/10/07 08:42:53.011999

Which detected changes become alerts, given the user's preferences.
"""

from bounty_board.domain import alerts
from bounty_board.domain.alerts import Alert
from bounty_board.domain.diff import Diff
from bounty_board.domain.events import REGIONAL, EventPage, Regional
from bounty_board.domain.preferences import Settings


def page_alerts(
    diff: Diff[str, EventPage],
    previous: dict[str, EventPage],
    settings: Settings,
    locations: dict[str, list[str]] | None = None,
) -> list[Alert]:
    """``locations`` maps new pages' URLs to their venues, for their alerts; a page missing from it couldn't be read."""
    where = locations or {}

    def wanted(page: EventPage) -> bool:
        return settings.matches_keywords(f"{page.title} {page.kind}")

    found: list[Alert] = []
    if settings.alerts.new_events:
        found += [alerts.new_event(p, where.get(p.url)) for p in diff.added if wanted(p)]
    if settings.alerts.changes:
        found += [alerts.event_changed(m.value, m.changes) for m in diff.changed if wanted(m.value)]
    if settings.alerts.removals:
        found += [alerts.event_removed(previous[url]) for url in diff.removed if wanted(previous[url])]
    return found


def regional_alerts(
    diff: Diff[int, Regional],
    new_ids: list[int],
    previous: dict[int, Regional],
    settings: Settings,
    tournament: str = REGIONAL,
) -> list[Alert]:
    """Alerts for one tournament page's diff; ``tournament`` is that page's type (Regional, Treasure Cup, ...)."""

    def wanted(regional: Regional) -> bool:
        return settings.alerts_for(regional.region, tournament)

    found: list[Alert] = []
    if settings.alerts.new_regionals:
        found += [alerts.new_regional(i, r, tournament) for i, r in zip(new_ids, diff.added, strict=True) if wanted(r)]
    if settings.alerts.changes:
        found += [
            alerts.regional_changed(m.key, m.value, m.changes, m.restored, tournament)
            for m in diff.matched
            if (m.changes or m.restored) and wanted(m.value)
        ]
    if settings.alerts.removals:
        found += [alerts.regional_removed(i, previous[i], tournament) for i in diff.removed if wanted(previous[i])]
    return found
