#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.293342
Revised: 2026/11/15 00:17:44.287783

Use case: locate venues (cached, with their country) and the user's home location.
"""

import logging
import threading

from bounty_board.application.clock import Clock
from bounty_board.application.ports.geocoding import GeocodeError, Geocoder
from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.application.ports.store import UnitOfWorkFactory
from bounty_board.domain.geo import Coordinates
from bounty_board.i18n import decimal, t

logger = logging.getLogger("bounty_board.application.geocode_venues")


class GeocodeVenues:
    def __init__(self, uow: UnitOfWorkFactory, geocoder: Geocoder, settings: SettingsRepository, clock: Clock) -> None:
        self._uow = uow
        self._geocoder = geocoder
        self._settings = settings
        self._clock = clock

    def missing(self) -> list[str]:
        """Venues never looked up, plus located ones whose country was never asked for."""
        with self._uow() as uow:
            known, countries = uow.venues.known(), uow.venues.countries()
            venues = {t.regional.venue for t in uow.events.regionals() if t.regional.venue}
        return sorted(v for v in venues if v not in known or (known[v] is not None and countries.get(v) is None))

    def fill_missing(self, stop: threading.Event) -> int:
        """Look up every venue in ``missing()``; returns how many were stored. Stops early when ``stop`` is set."""
        stored = 0
        # one venue after another on purpose: Nominatim allows one request a second (the geocoder waits it out)
        for venue in self.missing():
            if stop.is_set():
                logger.info("venue geocoding interrupted after %d", stored)
                break
            try:
                found = self._geocoder.locate(venue)
            except GeocodeError as ex:
                logger.warning("venue geocoding paused: %s", ex)
                break  # service unreachable: retry on the next check rather than caching a false miss
            with self._uow() as uow:
                uow.venues.put(venue, found, self._clock())
            stored += 1
        if stored:
            logger.info("geocoded %d venue(s)", stored)
        return stored

    def set_home(self, place: str) -> Coordinates | None:
        """Locate ``place`` and save it as home; ``None`` (and nothing saved) when not found.

        Raises ``GeocodeError`` when the service can't be reached.
        """
        found = self._geocoder.locate(place)
        if found is None:
            return None
        self._save_home(place, found.coordinates)
        logger.info("home location set")  # never the address: the logs go into the diagnostics file
        return found.coordinates

    def set_home_at(self, where: Coordinates) -> None:
        """Save a point picked on the map as home; its label is its coordinates."""
        self._save_home(t("home.map_point", lat=decimal(where.latitude, 4), lon=decimal(where.longitude, 4)), where)
        logger.info("home location picked on the map")

    def _save_home(self, label: str, where: Coordinates) -> None:
        def change(s):
            s.home.label, s.home.latitude, s.home.longitude = label, where.latitude, where.longitude

        self._settings.update(change)

    def clear_home(self) -> None:
        def change(s):
            s.home.label, s.home.latitude, s.home.longitude = "", None, None

        self._settings.update(change)
        logger.info("home location cleared")
