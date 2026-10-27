#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.927969
Revised: 2026/10/19 13:05:14.673444

Read side for the UI: Regionals and event pages enriched with what the UI
shows (parsed dates, registration opening, coordinates, distance from home,
entry price, prizes), store events near home, plus the notification log and
check history. Each tournament carries its venue's country and the players
going to it.
"""

import datetime as dt
from dataclasses import dataclass

from bounty_board import i18n
from bounty_board.application.clock import Clock, local_date
from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.application.ports.store import NotificationRecord, RunRecord, UnitOfWorkFactory
from bounty_board.application.store_events import distance_from, home_of
from bounty_board.domain.calendar import CalendarEntry, build_calendar
from bounty_board.domain.dates import DateRange, parse_date_range
from bounty_board.domain.events import REGIONAL, TOURNAMENT_TYPES, FieldChange, Regional, city_of, tournament_type
from bounty_board.domain.geo import Coordinates, distance_km
from bounty_board.domain.phone_countries import country_in_address
from bounty_board.domain.preferences import KNOWN_REGIONS
from bounty_board.domain.pricing import TicketPrice
from bounty_board.domain.prizes import PrizeGallery, PrizeTable
from bounty_board.domain.registration import parse_registration_opening
from bounty_board.domain.store_events import StoreEvent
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
    price: TicketPrice | None = None
    prizes: PrizeTable = ()
    prize_pictures: PrizeGallery = ()
    tournament: str = REGIONAL
    """Regional, Treasure Cup, Extra Grand Battle... (from the page title)."""
    country: str = ""
    """ISO code of the venue's country (from geocoding, else the address); empty when unknown."""
    going: frozenset[int] = frozenset()
    """IDs of the players going."""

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


@dataclass(frozen=True, slots=True)
class StoreEventView:
    event: StoreEvent
    distance_km: float | None
    favourite: bool
    first_seen: dt.datetime
    removed_at: dt.datetime | None
    last_changed_at: dt.datetime | None

    def days_until(self, today: dt.date) -> int:
        return (self.event.starts_at.date() - today).days

    def is_past(self, now: dt.datetime) -> bool:
        return self.event.starts_at < now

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
            tracked, located, countries = uow.events.regionals(), uow.venues.known(), uow.venues.countries()
            going = uow.attendance.all()
            prices, prizes, pictures = uow.prices.all(), uow.prizes.all(), uow.prizes.pictures()
            pages = {p.page.url: p for p in uow.events.pages()}
        views = []
        for t in tracked:
            span = parse_date_range(t.regional.date_text)
            opens = (
                parse_registration_opening(t.regional.registration_note, span.start if span else None, today)
                if t.regional.registration_note
                else None
            )
            where = located.get(t.regional.venue)
            on_page = pages.get(t.regional.page_url)
            views.append(
                RegionalView(
                    id=t.id,
                    regional=t.regional,
                    span=span,
                    first_seen=t.first_seen,
                    removed_at=t.removed_at,
                    last_changed_at=_latest(t.last_changed_at, on_page.last_changed_at if on_page else None),
                    registration_opens_at=opens,
                    coordinates=where,
                    distance_km=distance_km(origin, where) if origin and where else None,
                    price=prices.get(t.id),
                    prizes=prizes.get(t.regional.page_url, ()),
                    prize_pictures=pictures.get(t.regional.page_url, ()),
                    tournament=tournament_type(on_page.page.title if on_page else ""),
                    country=countries.get(t.regional.venue) or _address_country(t.regional.venue),
                    going=going.get(t.id, frozenset()),
                )
            )
        return views

    def store_events(self, radius_km: int | None = None) -> list[StoreEventView]:
        """Stored store events within ``radius_km`` of home (default: the listed radius, ``Settings.store_radius_km``;
        all of them when home isn't set), by start time."""
        settings = self._settings.current
        origin, stores = home_of(settings), settings.stores
        radius = radius_km or settings.store_radius_km
        with self._uow() as uow:
            tracked = uow.store_events.tracked()
        views = []
        for t in tracked:
            km = distance_from(origin, t.event)
            if km is not None and km > radius:
                continue
            views.append(
                StoreEventView(
                    event=t.event,
                    distance_km=km,
                    favourite=t.event.store_id in stores.favourite_stores,
                    first_seen=t.first_seen,
                    removed_at=t.removed_at,
                    last_changed_at=t.last_changed_at,
                )
            )
        return views

    def store_event_changes(self, event_id: int) -> list[tuple[dt.datetime, FieldChange]]:
        with self._uow() as uow:
            return uow.store_events.changes(event_id)

    def store_names(self) -> dict[int, str]:
        with self._uow() as uow:
            return uow.store_events.store_names()

    def pages(self) -> list[TrackedPage]:
        with self._uow() as uow:
            return uow.events.pages()

    def regions(self, views: list[RegionalView]) -> list[str]:
        seen = {v.regional.region for v in views if v.regional.region}
        return [r for r in KNOWN_REGIONS if r in seen] + sorted(seen - set(KNOWN_REGIONS))

    def tournament_types(self, views: list[RegionalView]) -> list[str]:
        """Types present in ``views``: known ones in display order, then any others alphabetically."""
        seen = {v.tournament for v in views}
        return [t for t in TOURNAMENT_TYPES if t in seen] + sorted(seen - set(TOURNAMENT_TYPES))

    def changes(self, regional_id: int) -> list[tuple[dt.datetime, FieldChange]]:
        """The Regional's own changes and its page's (prizes, title...), newest first."""
        with self._uow() as uow:
            own = uow.events.changes(regional_id)
            page_url = next((t.regional.page_url for t in uow.events.regionals() if t.id == regional_id), None)
            shared = uow.events.page_changes(page_url) if page_url else []
        return sorted(own + shared, key=lambda entry: entry[0], reverse=True)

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
                summary=f"{v.tournament} - {v.city}",
                location=v.regional.venue,
                description=i18n.t("calendar.description", organizer=v.regional.organizer, link=v.regional.link),
                url=v.regional.link,
            )
            for v in views
            if v.span is not None
        ]
        return build_calendar(entries, self._clock())


def _address_country(venue: str) -> str:
    found = country_in_address(venue)
    return found.code if found else ""


def _latest(*stamps: dt.datetime | None) -> dt.datetime | None:
    return max((s for s in stamps if s is not None), default=None)
