#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:25.753159
Revised: 2026/11/15 00:17:47.055510

Use case: keep the store events near home up to date, and say which of
them are worth an alert.

Every check searches Bandai TCG+ around the home location for the next
``SEARCH_DAYS`` days and diffs the result against what is stored, by TCG+ ID.

An event seen for the first time only counts as *new* when the store listed
it after the previous search. Events that merely came into range (first
search, a bigger radius, a new home) are stored quietly instead of arriving
as a burst of alerts.

Alerts go out for the event types picked in settings, at favourite stores
and within the alert radius.
Reminders and registration openings are clock-driven (``due``), sent once
per start time / opening time, like the Regional ones. With "entered only"
on, reminders go out just for the events a player signed in to TCG+ is
entered in (``EntryBook``).

The search covers the wider of the radius in settings and the one picked on
the Stores tab; ``covers`` says whether the last search reached a radius, so
widening the tab's can search again straight away (``Scheduler.trigger_stores_check``).
"""

import datetime as dt
import logging
from dataclasses import dataclass, field
from functools import partial
from typing import Protocol

from bounty_board.application.clock import Clock, local_date
from bounty_board.application.failures import Source, failure_text
from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.application.ports.site import SourceError
from bounty_board.application.ports.store import UnitOfWork, UnitOfWorkFactory
from bounty_board.application.ports.store_events import StoreEventSource
from bounty_board.application.timed_alerts import opening_pending, sent_since_change
from bounty_board.domain import alerts
from bounty_board.domain.alerts import Alert, AlertKind
from bounty_board.domain.geo import Coordinates, distance_km
from bounty_board.domain.preferences import Settings
from bounty_board.domain.store_events import StoreEvent, diff_store_events
from bounty_board.i18n import t

logger = logging.getLogger("bounty_board.application.store_events")

SEARCH_DAYS = 60
LISTED_SLACK = dt.timedelta(hours=1)
"""Clock skew allowed between TCG+'s "listed at" and our last search."""


@dataclass(frozen=True, slots=True)
class StoreUpdate:
    alerts: list[Alert] = field(default_factory=list)
    found: int = 0
    problem: str = ""


def home_of(settings: Settings) -> Coordinates | None:
    home = settings.home
    if home.latitude is None or home.longitude is None:
        return None
    return Coordinates(home.latitude, home.longitude)


def distance_from(origin: Coordinates | None, event: StoreEvent) -> float | None:
    if origin is None or event.coordinates is None:
        return None
    return distance_km(origin, event.coordinates)


class EntryBook(Protocol):
    def entered_by_anyone(self, event_id: int) -> bool:
        """Whether a player signed in to TCG+ is entered in the event (``StoreEntries``)."""
        ...


class StoreEvents:
    def __init__(
        self,
        uow: UnitOfWorkFactory,
        source: StoreEventSource,
        settings: SettingsRepository,
        clock: Clock,
        entries: EntryBook,
    ) -> None:
        self._uow = uow
        self._source = source
        self._settings = settings
        self._clock = clock
        self._entries = entries
        self._searched: tuple[Coordinates, int] | None = None
        """Home and radius of the last complete search this run; ``None`` until one succeeds.

        A cut-short search doesn't count: it can't vouch for the area, so the Stores tab asks again."""

    def covers(self, radius_km: int) -> bool:
        """Whether the last search this run reached ``radius_km`` around the current home."""
        origin = home_of(self._settings.current)
        return self._searched is not None and self._searched[0] == origin and self._searched[1] >= radius_km

    def update(self) -> StoreUpdate:
        settings, now = self._settings.current, self._clock()
        origin = home_of(settings)
        if not settings.stores.enabled:
            logger.debug("store events are turned off")
            return StoreUpdate()
        if origin is None:
            logger.info("store events skipped: no home location set")
            return StoreUpdate()
        radius, today = settings.store_search_radius_km, local_date(now)
        last_day = today + dt.timedelta(days=SEARCH_DAYS)
        try:
            listing = self._source.search(origin, radius, today, last_day)
        except SourceError as ex:
            logger.warning("store event search failed: %s", ex)
            return StoreUpdate(problem=t("failure.store_events", error=failure_text(ex, Source.TCG_PLUS)))
        if listing.complete:
            self._searched = (origin, radius)
        else:
            logger.warning("store event search was cut short: %d km around home not marked as covered", radius)

        def in_range(e: StoreEvent) -> bool:
            km = distance_from(origin, e)
            return km is None or km <= radius

        def expected(e: StoreEvent) -> bool:
            """Should still be listed: not started yet, inside the searched area and window."""
            return listing.complete and now < e.starts_at and e.starts_at.date() <= last_day and in_range(e)

        fetched = [e for e in listing.events if in_range(e)]
        with self._uow() as uow:
            stored = uow.store_events.stored()
            previous_sync = uow.store_events.last_sync()
            diff = diff_store_events(stored, fetched, expected)
            uow.store_events.apply_diff(diff, now)
        logger.info(
            "store events: %d within %d km of home (%d new, %d changed, %d gone)",
            len(fetched),
            radius,
            len(diff.added),
            len(diff.changed),
            len(diff.removed),
        )

        def wanted(e: StoreEvent) -> bool:
            return settings.stores.alerts_for(e.store_id, distance_from(origin, e), e.kind)

        def newly_listed(e: StoreEvent) -> bool:
            return previous_sync is not None and (e.listed_at is None or e.listed_at >= previous_sync - LISTED_SLACK)

        found: list[Alert] = []
        if settings.alerts.new_store_events:
            found += [alerts.new_store_event(e) for e in diff.added if newly_listed(e) and wanted(e)]
        for m in diff.matched:
            if not (m.changes or m.restored) or not wanted(m.value):
                continue
            cancelled = m.value.cancelled and any(c.field == "cancelled" for c in m.changes)
            if settings.alerts.removals if cancelled else settings.alerts.changes:
                found.append(alerts.store_event_changed(m.value, m.changes, m.restored))
        if settings.alerts.removals:
            found += [alerts.store_event_removed(stored[i].event) for i in diff.removed if wanted(stored[i].event)]
        problem = "" if listing.complete else t("failure.store_events_truncated")
        return StoreUpdate(found, len(fetched), problem)

    def toggle_favourite(self, store_id: int) -> bool:
        """Mark or unmark a favourite store; returns whether it is one now."""

        def change(s: Settings) -> None:
            chosen = s.stores.favourite_stores
            s.stores.favourite_stores = (
                [i for i in chosen if i != store_id] if store_id in chosen else [*chosen, store_id]
            )

        favourite = store_id in self._settings.update(change).stores.favourite_stores
        logger.info("store %d %s favourites", store_id, "added to" if favourite else "removed from")
        return favourite

    def due(self) -> list[Alert]:
        """Reminders and registration openings that are due now."""
        settings, now = self._settings.current, self._clock()
        if not settings.stores.enabled:
            return []
        origin, today = home_of(settings), local_date(now)
        lead = dt.timedelta(minutes=settings.registration_lead_minutes)
        due: list[Alert] = []
        with self._uow() as uow:
            for t in uow.store_events.tracked():
                e = t.event
                if t.removed_at is not None or e.cancelled or e.starts_at <= now:
                    continue
                if not settings.stores.alerts_for(e.store_id, distance_from(origin, e), e.kind):
                    continue
                days_left = (e.starts_at.date() - today).days
                if (
                    settings.alerts.reminders
                    and (not settings.alerts.reminders_entered_only or self._entries.entered_by_anyone(e.id))
                    and days_left <= settings.stores.remind_days_before
                    and not _sent(uow, AlertKind.STORE_REMINDER, e.id, "starts_at")
                ):
                    due.append(alerts.store_reminder(e, days_left))
                opens = e.registration_opens_at
                if settings.alerts.registration_opening and opening_pending(
                    opens,
                    lead,
                    now,
                    partial(_sent, uow, AlertKind.STORE_REGISTRATION_OPENING, e.id, "registration_opens_at"),
                ):
                    due.append(alerts.store_registration_opening(e))
        if due:
            logger.info("%d store event alert(s) due", len(due))
        return due


def _sent(uow: UnitOfWork, kind: AlertKind, event_id: int, field_name: str) -> bool:
    return sent_since_change(
        uow.notifications.sent_for_store_event, uow.store_events.last_change, kind, event_id, field_name
    )
