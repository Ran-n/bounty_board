#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:26.107673
Revised: 2026/12/22 23:57:29.118358

``StoreEventSource`` for Bandai TCG+: its public event search, the one the
TCG+ website itself uses. No account is needed.

The search is narrowed to the wanted radius around a point (the TCG+
website only offers 5, 10, 25 and 50 km, but the API takes any); that point is the user's home, so the
request's query string is never logged or put in an error (``SiteClient`` leaves it out). Results come in
pages of ``PAGE_SIZE``; at most ``MAX_PAGES`` are read per search, and the
listing is flagged incomplete when that wasn't enough.
"""

import datetime as dt
import json
import logging
from urllib.parse import urlencode

from bounty_board.adapters.official_site.client import PageFetcher
from bounty_board.adapters.tcg_plus.parser import ResponseError, parse_event_list
from bounty_board.application.ports.site import SiteLayoutError
from bounty_board.domain.geo import Coordinates
from bounty_board.domain.store_events import StoreEvent, StoreListing

logger = logging.getLogger("bounty_board.adapters.tcg_plus.source")

EVENT_LIST_URL = "https://api.bandai-tcg-plus.com/api/user/event/list"
ONE_PIECE_EN = 4
"""TCG+ ``game_title_id`` of the ONE PIECE CARD GAME (English)."""
PAGE_SIZE = 100
MAX_PAGES = 10


class TcgPlusEvents:
    def __init__(self, client: PageFetcher) -> None:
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
            "distance": radius_km,
        }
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
        text = self._client.fetch(f"{EVENT_LIST_URL}?{urlencode(query)}")
        try:
            return parse_event_list(json.loads(text))
        except (json.JSONDecodeError, ResponseError) as ex:
            raise SiteLayoutError(f"TCG+ event search: {ex}") from ex
