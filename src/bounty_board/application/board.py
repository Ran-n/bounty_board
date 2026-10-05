#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.927969
Revised: 2026/10/04 16:56:01.129127

Read side for the UI: Regionals and event pages enriched with what the UI
shows (parsed dates, registration opening, coordinates, distance from home),
plus the notification log and check history.
"""

import datetime as dt
from dataclasses import dataclass

from bounty_board.application.clock import Clock, local_date
from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.application.ports.store import NotificationRecord, RunRecord, UnitOfWorkFactory
from bounty_board.domain.calendar import CalendarEntry, build_calendar
from bounty_board.domain.dates import DateRange, parse_date_range
from bounty_board.domain.events import FieldChange, Regional, city_of
from bounty_board.domain.geo import Coordinates, distance_km
from bounty_board.domain.preferences import KNOWN_REGIONS
from bounty_board.domain.registration import parse_registration_opening
from bounty_board.domain.tracking import TrackedPage

RECENT = dt.timedelta(days=7)
"""How long an event counts as NEW / CHANGED after it was first seen / last changed."""


@dataclass(frozen=True, slots=True)
class RegionalView:
    id: int
    regional: Regional
    span: DateRange | None
    first_seen: dt.datetime
    removed_at: dt.datetime | None
    last_changed_at: dt.datetime | None
    registration_opens_at: dt.datetime | None
    coordinates: Coordinates | None
    distance_km: float | None

    @property
    def city(self) -> str:
        return city_of(self.regional.venue)

    def days_until(self, today: dt.date) -> int | None:
        return None if self.span is None else (self.span.start - today).days

    def is_ongoing(self, today: dt.date) -> bool:
        return self.span is not None and self.span.start < today <= self.span.end

    def is_past(self, today: dt.date) -> bool:
        return self.span is not None and self.span.end < today

    def is_new(self, now: dt.datetime) -> bool:
        return now - self.first_seen <= RECENT

    def is_changed(self, now: dt.datetime) -> bool:
        return self.last_changed_at is not None and now - self.last_changed_at <= RECENT


class Board:
    def __init__(self, uow: UnitOfWorkFactory, settings: SettingsRepository, clock: Clock) -> None:
        self._uow = uow
        self._settings = settings
        self._clock = clock

    def now(self) -> dt.datetime:
        return self._clock()

    def today(self) -> dt.date:
        return local_date(self._clock())

    def regionals(self) -> list[RegionalView]:
        home = self._settings.current.home
        origin = Coordinates(home.latitude, home.longitude) if home.is_set else None
        today = self.today()
        with self._uow() as uow:
            tracked, located = uow.events.regionals(), uow.venues.known()
        views = []
        for t in tracked:
            span = parse_date_range(t.regional.date_text)
            opens = (
                parse_registration_opening(t.regional.registration_note, span.start if span else None, today)
                if t.regional.registration_note
                else None
            )
            where = located.get(t.regional.venue)
            views.append(
                RegionalView(
                    id=t.id,
                    regional=t.regional,
                    span=span,
                    first_seen=t.first_seen,
                    removed_at=t.removed_at,
                    last_changed_at=t.last_changed_at,
                    registration_opens_at=opens,
                    coordinates=where,
                    distance_km=distance_km(origin, where) if origin and where else None,
                )
            )
        return views

    def pages(self) -> list[TrackedPage]:
        with self._uow() as uow:
            return uow.events.pages()

    def regions(self, views: list[RegionalView]) -> list[str]:
        seen = {v.regional.region for v in views if v.regional.region}
        return [r for r in KNOWN_REGIONS if r in seen] + sorted(seen - set(KNOWN_REGIONS))

    def changes(self, regional_id: int) -> list[tuple[dt.datetime, FieldChange]]:
        with self._uow() as uow:
            return uow.events.changes(regional_id)

    def notifications(self, limit: int = 200) -> list[NotificationRecord]:
        with self._uow() as uow:
            return uow.notifications.recent(limit)

    def unread_count(self) -> int:
        with self._uow() as uow:
            return uow.notifications.unread_count()

    def mark_all_read(self) -> int:
        with self._uow() as uow:
            return uow.notifications.mark_all_read(self._clock())

    def last_run(self) -> RunRecord | None:
        with self._uow() as uow:
            return uow.runs.last()

    def calendar(self, views: list[RegionalView]) -> str:
        entries = [
            CalendarEntry(
                uid=f"regional-{v.id}@bounty_board",
                start=v.span.start,
                end=v.span.end,
                summary=f"OPTCG Regional - {v.city}",
                location=v.regional.venue,
                description=f"Organizer: {v.regional.organizer}\nRegistration: {v.regional.link}",
                url=v.regional.link,
            )
            for v in views
            if v.span is not None
        ]
        return build_calendar(entries, self._clock())
