#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:26.107673
Revised: 2026/10/06 11:06:26.107673

``StoreEventSource`` for Bandai TCG+: its public event search, the one the
TCG+ website itself uses. No account is needed.

The search can be narrowed to 5, 10, 25 or 50 km around a point; the
smallest of those covering the wanted radius is asked for. Results come in
pages of ``PAGE_SIZE``; at most ``MAX_PAGES`` are read per search, and the
listing is flagged incomplete when that wasn't enough.
"""

import datetime as dt
import json
import logging
from urllib.parse import urlencode

from bounty_board.adapters.official_site.client import SiteClient
from bounty_board.adapters.tcg_plus.parser import ResponseError, parse_event_list
from bounty_board.application.ports.site import SiteLayoutError
from bounty_board.domain.geo import Coordinates
from bounty_board.domain.preferences import STORE_SEARCH_RADII_KM
from bounty_board.domain.store_events import StoreEvent, StoreListing

logger = logging.getLogger("bounty_board.adapters.tcg_plus.source")

API_URL = "https://api.bandai-tcg-plus.com/api/user/event/list"
ONE_PIECE_EN = 4
"""TCG+ ``game_title_id`` of the ONE PIECE CARD GAME (English)."""
PAGE_SIZE = 100
MAX_PAGES = 10


def search_radius(radius_km: int) -> int | None:
    """Radius to ask TCG+ for; ``None`` (no limit) when the wanted one is bigger than any it offers."""
    return next((r for r in STORE_SEARCH_RADII_KM if r >= radius_km), None)


class TcgPlusEvents:
    def __init__(self, client: SiteClient) -> None:
        self._client = client

    def search(self, centre: Coordinates, radius_km: int, first_day: dt.date, last_day: dt.date) -> StoreListing:
        query: dict[str, object] = {
            "game_title_id": ONE_PIECE_EN,
            "current_lat": centre.latitude,
            "current_lng": centre.longitude,
            "start_date": first_day.isoformat(),
            "end_date": last_day.isoformat(),
            "limit": PAGE_SIZE,
            "order": 1,
        }
        distance = search_radius(radius_km)
        if distance is not None:
            query["distance"] = distance
        events: dict[int, StoreEvent] = {}
        for number in range(MAX_PAGES):
            found, total = self._page(query | {"offset": number * PAGE_SIZE})
            events.update((e.id, e) for e in found)
            if (number + 1) * PAGE_SIZE >= total:
                logger.info("TCG+: %d store events (%d results)", len(events), total)
                return StoreListing(list(events.values()))
        logger.warning("TCG+: more than %d results; read the first %d", MAX_PAGES * PAGE_SIZE, len(events))
        return StoreListing(list(events.values()), complete=False)

    def _page(self, query: dict[str, object]) -> tuple[list[StoreEvent], int]:
        text = self._client.fetch(f"{API_URL}?{urlencode(query)}")
        try:
            return parse_event_list(json.loads(text))
        except (json.JSONDecodeError, ResponseError) as ex:
            raise SiteLayoutError(f"TCG+ event search: {ex}") from ex
