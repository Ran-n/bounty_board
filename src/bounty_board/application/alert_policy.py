#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.853690
Revised: 2026/11/02 08:41:00.106481

Which detected changes become alerts, given the user's preferences.
"""

import datetime as dt

from bounty_board.domain import alerts
from bounty_board.domain.alerts import Alert
from bounty_board.domain.diff import Diff
from bounty_board.domain.events import REGIONAL, EventPage, Regional
from bounty_board.domain.preferences import Settings


def page_wanted(settings: Settings, page: EventPage) -> bool:
    """Whether the user's keywords let alerts about this page through."""
    return settings.matches_keywords(f"{page.title} {page.kind}")


def page_alerts(
    diff: Diff[str, EventPage],
    previous: dict[str, EventPage],
    settings: Settings,
    today: dt.date,
    locations: dict[str, list[str]] | None = None,
) -> list[Alert]:
    """``locations`` maps new pages' URLs to their venues, for their alerts; a page missing from it couldn't be read.
    ``today`` tells an ended event from one taken down early."""
    where = locations or {}

    def wanted(page: EventPage) -> bool:
        return page_wanted(settings, page)

    found: list[Alert] = []
    if settings.alerts.new_events:
        found += [alerts.new_event(p, where.get(p.url)) for p in diff.added if wanted(p)]
    if settings.alerts.changes:
        found += [alerts.event_changed(m.value, m.changes) for m in diff.changed if wanted(m.value)]
    gone = [previous[url] for url in diff.removed if wanted(previous[url])]
    found += [alerts.event_removed(p, today) for p in gone if _gone_wanted(settings, p.period, today)]
    return found


def regional_alerts(
    diff: Diff[int, Regional],
    new_ids: list[int],
    previous: dict[int, Regional],
    settings: Settings,
    today: dt.date,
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
    found += [
        alerts.regional_removed(i, previous[i], today, tournament)
        for i in diff.removed
        if wanted(previous[i]) and _gone_wanted(settings, previous[i].date_text, today)
    ]
    return found


def _gone_wanted(settings: Settings, dates: str, today: dt.date) -> bool:
    """Whether to alert about something that left the site: ended ones and removed ones have their own switch."""
    return settings.alerts.ended if alerts.ended_on(dates, today) else settings.alerts.removals
