#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:24.862795
Revised: 2026/11/02 08:40:57.705479

Venue geocoding through OpenStreetMap Nominatim.

Nominatim's usage policy: at most one request per second and an identifying
User-Agent. Results are cached by the caller, so each venue is looked up once.
Venue strings often carry street details Nominatim can't resolve, so shorter
fallbacks are tried: the whole string, then the same with the room dropped
from the venue name ("X Convention Centre - Ballroom ABCD", "X Center
Exhibit Hall D" → "X Convention Centre", "X Center"), then the last three
parts, then the last two ("City, Country"). The match's country comes from
its address details.

The place asked for can be the user's home: it is never logged or put in an error, only counted.
"""

import logging
import re
import threading
import time

import httpx

from bounty_board.adapters.http_errors import one_line
from bounty_board.adapters.http_identity import GEOCODER_USER_AGENT
from bounty_board.application.ports.geocoding import GeocodeError
from bounty_board.domain.geo import Coordinates, Place

logger = logging.getLogger("bounty_board.adapters.nominatim.geocoder")

NOMINATIM_URL = "https://nominatim.openstreetmap.org/search"
MIN_INTERVAL_S = 1.1


class NominatimGeocoder:
    def __init__(self, client: httpx.Client, min_interval_s: float = MIN_INTERVAL_S) -> None:
        self._client = client
        self._min_interval = min_interval_s
        self._lock = threading.Lock()
        self._last_request = 0.0

    def locate(self, query: str) -> Place | None:
        """Where ``query`` is (and its country) or ``None`` when nothing matches. Raises ``GeocodeError`` on failure."""
        candidates = candidate_queries(query)
        for number, candidate in enumerate(candidates, 1):
            found = self._search(candidate)
            if found is not None:
                logger.debug("geocoded via query %d of %d", number, len(candidates))
                return found
        logger.warning("no geocoding match among %d queries", len(candidates))
        return None

    def _search(self, query: str) -> Place | None:
        with self._lock:
            wait = self._last_request + self._min_interval - time.monotonic()
            if wait > 0:
                time.sleep(wait)
            try:
                response = self._client.get(
                    NOMINATIM_URL,
                    params={"q": query, "format": "jsonv2", "limit": 1, "addressdetails": 1},
                    headers={"User-Agent": GEOCODER_USER_AGENT},
                    timeout=20,
                )
                response.raise_for_status()
                results = response.json()
            except (httpx.HTTPError, ValueError) as ex:
                # httpx's own texts quote the URL, query (the place) included
                reason = one_line(ex) if isinstance(ex, httpx.HTTPError) else f"{type(ex).__name__}: {ex}"
                logger.warning("geocoding failed: %s", reason)
                raise GeocodeError(reason) from ex
            finally:
                self._last_request = time.monotonic()
        if not results:
            return None
        try:
            best = results[0]  # an error object instead of a list has no 0
            country = str((best.get("address") or {}).get("country_code", "")).upper()
            return Place(Coordinates(float(best["lat"]), float(best["lon"])), country)
        except (KeyError, IndexError, TypeError, AttributeError, ValueError) as ex:
            logger.warning("geocoding gave an unreadable answer: %s: %s", type(ex).__name__, ex)
            raise GeocodeError(f"unreadable answer from Nominatim ({type(ex).__name__}: {ex})") from ex


def candidate_queries(venue: str) -> list[str]:
    parts = [p.strip().rstrip(".") for p in venue.split(",") if p.strip()]
    without_room = ", ".join([_without_room(parts[0]), *parts[1:]]) if parts else ""
    candidates = [", ".join(parts), without_room, ", ".join(parts[-3:]), ", ".join(parts[-2:])]
    return [c for i, c in enumerate(candidates) if c and c not in candidates[:i]]


_ROOM = re.compile(r"\s+-\s+.*$|\s+(?:exhibit(?:ion)?\s+)?(?:hall|ballroom|room|suite|salon)\b.*$", re.IGNORECASE)


def _without_room(name: str) -> str:
    return _ROOM.sub("", name).strip()
